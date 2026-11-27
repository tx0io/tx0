//! A stable textual form of bodies, for tests and debugging.

use std::fmt::{self, Write};

use crate::body::{
    Block, BlockId, Body, BodyFlags, Callee, Constant, Edge, Inst, OpKind, ParamKind, Place, Terminator,
    ValueId,
};

impl Body {
    /// The body as text: a header, then each block with its parameters, instructions and
    /// terminator. Values are numbered as in the body, and named after the source variable
    /// they were first assigned to. Positions are left out, so the text changes only when
    /// the body does.
    #[must_use]
    pub fn dump(&self) -> String {
        let mut out = String::new();
        let _ = self.write_dump(&mut out);
        out
    }

    fn write_dump(&self, out: &mut String) -> fmt::Result {
        write!(out, "{:?} {}", self.kind, self.func)?;
        let params: Vec<String> = self
            .params
            .iter()
            .map(|p| {
                let prefix = match p.kind {
                    ParamKind::Positional => "",
                    ParamKind::Receiver => "recv ",
                    ParamKind::Rest => "...",
                };
                format!("{prefix}{}", self.symbol(p.name))
            })
            .collect();
        write!(out, "({})", params.join(", "))?;
        if !self.captures.is_empty() {
            let captures: Vec<String> = self
                .captures
                .iter()
                .map(|c| format!("{}{}", self.symbol(c.name), if c.by_cell { " cell" } else { "" }))
                .collect();
            write!(out, " captures({})", captures.join(", "))?;
        }
        let flags: Vec<&str> = [
            (BodyFlags::OPAQUE, "opaque"),
            (BodyFlags::SYNTAX_ERRORS, "syntax-errors"),
            (BodyFlags::HAS_HANDLERS, "handlers"),
        ]
        .into_iter()
        .filter(|(flag, _)| self.flags.contains(*flag))
        .map(|(_, name)| name)
        .collect();
        if !flags.is_empty() {
            write!(out, " flags({})", flags.join(", "))?;
        }
        out.push('\n');
        for id in self.block_ids() {
            self.write_block(out, id, self.block(id))?;
        }
        Ok(())
    }

    fn write_block(&self, out: &mut String, id: BlockId, block: &Block) -> fmt::Result {
        write!(out, "{id}")?;
        if !block.params.is_empty() {
            let params: Vec<String> = block
                .params
                .iter()
                .map(|&p| match self.value(p).name {
                    Some(name) => format!("{p} {}", self.symbol(name)),
                    None => p.to_string(),
                })
                .collect();
            write!(out, "({})", params.join(", "))?;
        }
        out.push_str(":\n");
        for inst in &block.insts {
            out.push_str("  ");
            self.write_inst(out, inst)?;
            if let Some(name) = inst.defs().first().and_then(|&d| self.value(d).name) {
                write!(out, "  // {}", self.symbol(name))?;
            }
            out.push('\n');
        }
        out.push_str("  ");
        self.write_term(out, &block.term)?;
        out.push('\n');
        Ok(())
    }

    fn write_inst(&self, out: &mut String, inst: &Inst) -> fmt::Result {
        if !inst.defs().is_empty() {
            write!(out, "{} = ", list(inst.defs()))?;
        }
        match inst {
            Inst::Const { value, .. } => write!(out, "const {}", self.constant_text(value)),
            Inst::Op { op, args, .. } => {
                out.push_str(op.name());
                match op {
                    OpKind::Convert(sym)
                    | OpKind::TypeAssert(sym)
                    | OpKind::TypeIs(sym)
                    | OpKind::Opaque(sym) => {
                        write!(out, " {}", self.symbol(*sym))?;
                    }
                    _ => {}
                }
                if !args.is_empty() {
                    write!(out, " {}", list(args))?;
                }
                Ok(())
            }
            Inst::Alloc { ty, site, .. } => {
                out.push_str("alloc");
                if let Some(ty) = ty {
                    write!(out, " {}", self.symbol(*ty))?;
                }
                write!(out, " #{site}")
            }
            Inst::Load { place, .. } => write!(out, "load {}", self.place_text(place)),
            Inst::Store { place, value } => write!(out, "store {}, {value}", self.place_text(place)),
            Inst::MakeClosure { func, captures, .. } => {
                write!(out, "closure {}({})", self.symbol(*func), list(captures))
            }
            Inst::Intrinsic { name, args, .. } => {
                write!(out, "intrinsic {}({})", self.symbol(*name), list(args))
            }
            Inst::Havoc { reason } => write!(out, "havoc {}", self.symbol(*reason)),
            Inst::Call(call) => write!(out, "call {}({})", self.callee_text(call.callee), list(&call.args)),
        }
    }

    fn write_term(&self, out: &mut String, term: &Terminator) -> fmt::Result {
        match term {
            Terminator::Goto(edge) => write!(out, "goto {}", edge_text(edge)),
            Terminator::Branch { cond, then, else_ } => {
                write!(out, "branch {cond}, {}, {}", edge_text(then), edge_text(else_))
            }
            Terminator::Switch { on, arms, default } => {
                write!(out, "switch {on} [")?;
                for (i, (constant, edge)) in arms.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    write!(out, "{}: {}", self.constant_text(constant), edge_text(edge))?;
                }
                write!(out, "] default {}", edge_text(default))
            }
            Terminator::Call { call, normal, unwind } => {
                write!(out, "call {}({})", self.callee_text(call.callee), list(&call.args))?;
                if !call.dsts.is_empty() {
                    write!(out, " -> {}", list(&call.dsts))?;
                }
                write!(out, " then {}", edge_text(normal))?;
                if let Some(unwind) = unwind {
                    write!(out, " unwind {}", edge_text(unwind))?;
                }
                Ok(())
            }
            Terminator::Return(values) => {
                out.push_str("return");
                if !values.is_empty() {
                    write!(out, " {}", list(values))?;
                }
                Ok(())
            }
            Terminator::Throw(value) => write!(out, "throw {value}"),
            Terminator::Unreachable => write!(out, "unreachable"),
        }
    }

    fn callee_text(&self, callee: Callee) -> String {
        match callee {
            Callee::Static(sym) => self.symbol(sym).to_owned(),
            Callee::Virtual { receiver, selector } => format!("{receiver}.{}", self.symbol(selector)),
            Callee::Value(value) => value.to_string(),
            Callee::Unknown(reason) => format!("?{}", self.symbol(reason)),
        }
    }

    /// A constant as dumps show it.
    #[must_use]
    pub fn constant_text(&self, constant: &Constant) -> String {
        match constant {
            Constant::Undef => "undef".to_owned(),
            Constant::Null => "null".to_owned(),
            Constant::Bool(b) => b.to_string(),
            Constant::Int(i) => i.to_string(),
            Constant::Number(text) => text.to_string(),
            Constant::Str(bytes) => format!("{:?}", String::from_utf8_lossy(bytes)),
            Constant::Zero => "zero".to_owned(),
            Constant::Func(sym) => format!("func {}", self.symbol(*sym)),
        }
    }

    fn place_text(&self, place: &Place) -> String {
        match *place {
            Place::Field { base, field } => format!("{base}.{}", self.symbol(field)),
            Place::Index { base, key: Some(key) } => format!("{base}[{key}]"),
            Place::Index { base, key: None } => format!("{base}[*]"),
            Place::Dynamic { base, key } => format!("{base}[dyn {key}]"),
            Place::Global(sym) => format!("global {}", self.symbol(sym)),
            Place::Cell(value) => format!("cell {value}"),
            Place::Deref(value) => format!("*{value}"),
        }
    }
}

fn list(values: &[ValueId]) -> String {
    values.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
}

fn edge_text(edge: &Edge) -> String {
    if edge.args.is_empty() {
        edge.block.to_string()
    } else {
        format!("{}({})", edge.block, list(&edge.args))
    }
}
