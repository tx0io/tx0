use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ANN_ASSIGN_STMT, BLOCK, EQ};
use tx0_rule::{Context, ProjectFile, Rule};

use crate::api::classes_based_on;

use super::info;

/// In Pydantic 2, `x: Optional[int]` or `x: int | None` only allows `None` as a value; the field
/// must still be given. Models written for Pydantic 1, where such fields defaulted to `None`,
/// then reject input that leaves them out. `= None` makes the field optional as meant.
///
/// A project that pins Pydantic 1 in `pyproject.toml`, `requirements.txt`, `setup.cfg` or
/// `setup.py` (`pydantic<2`, `pydantic==1.10.13`, `pydantic~=1.10`) is left alone: there
/// such a field is optional.
pub(crate) struct OptionalFieldWithoutDefault(RuleInfo);

impl OptionalFieldWithoutDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "optional-field-without-default",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a Pydantic model field is annotated as optional but has no default, so it is still required",
        ))
    }
}

impl Default for OptionalFieldWithoutDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OptionalFieldWithoutDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(PYDANTIC_PROJECT)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("None") && !cx.text_has("Optional") || cx.project() == Some("1") {
            return;
        }
        let mut scopes = None;
        for class in classes_based_on(cx, &mut scopes, &["pydantic.BaseModel", "pydantic.main.BaseModel"]) {
            let Some(body) = class.child(BLOCK) else { continue };
            for stmt in body.children().filter(|s| s.kind() == ANN_ASSIGN_STMT) {
                if stmt.child_token(EQ).is_some() {
                    continue;
                }
                let Some(annotation) = stmt.children().nth(1) else { continue };
                let text = annotation.text();
                let optional = text.starts_with(b"Optional[")
                    || text.starts_with(b"typing.Optional[")
                    || text.ends_with(b"| None")
                    || text.starts_with(b"None |");
                if optional {
                    cx.report(stmt, "an optional annotation without `= None` still makes the field required")
                        .emit();
                }
            }
        }
    }
}

/// The project files that may say which Pydantic the project takes.
const PYDANTIC_PROJECT: ProjectFile = ProjectFile {
    names: &["pyproject.toml", "requirements.txt", "setup.cfg", "setup.py"],
    fact: pydantic_major,
    inherit: true,
};

/// `1` when a requirement of the file keeps Pydantic below 2, else an empty string.
fn pydantic_major(content: &str) -> String {
    let below_two = content.lines().any(|line| {
        let line = line.split('#').next().unwrap_or_default().to_ascii_lowercase();
        let Some(at) = line.find("pydantic") else { return false };
        let rest = &line[at + "pydantic".len()..];
        // Not `pydantic-settings` or `pydantic_core`.
        if rest.starts_with(['-', '_']) || rest.starts_with(|c: char| c.is_ascii_alphanumeric()) {
            return false;
        }
        let spec: String = rest.chars().filter(|c| !c.is_whitespace() && *c != '"' && *c != '\'').collect();
        // Extras, as in `pydantic[email]==1.10.13`.
        let spec = match spec.strip_prefix('[') {
            Some(extras) => extras.split_once(']').map_or("", |(_, after)| after),
            None => &spec,
        };
        let spec = spec.trim_start_matches(['=', ':']).trim_start_matches('{');
        spec.split(',').any(|part| {
            let part = part.trim_start_matches("version=");
            ["<2", "<=1", "==1", "~=1", "^1", "~1", "1."].iter().any(|p| part.starts_with(p))
        })
    });
    if below_two { "1".to_owned() } else { String::new() }
}

#[cfg(test)]
mod tests {
    use super::pydantic_major;

    #[test]
    fn pydantic_1_is_read_from_requirements() {
        for pinned in [
            "pydantic==1.10.13\n",
            "fastapi\npydantic>=1.8,<2.0\n",
            "[project]\ndependencies = [\"pydantic<2\"]\n",
            "[tool.poetry.dependencies]\npydantic = \"^1.10\"\n",
            "install_requires = [\"pydantic ~= 1.10\"]\n",
            "pydantic[email]==1.10.13\n",
        ] {
            assert_eq!(pydantic_major(pinned), "1", "{pinned}");
        }
        for other in [
            "pydantic==2.5.0\n",
            "pydantic>=2\n",
            "pydantic\n",
            "pydantic-settings<2\n",
            "[tool.poetry.dependencies]\npydantic = \"^2.4\"\n",
            "",
        ] {
            assert_eq!(pydantic_major(other), "", "{other}");
        }
    }
}
