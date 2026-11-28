use tx0_csharp_rules::lower::{Declared, Lowered, NullableContext};

const FILE: &str = r#"
#nullable enable
using System;
using System.Collections.Generic;
using System.Linq;

namespace Shop.Orders
{
    public record Line(string Sku, int Count);

    public sealed class OrderService : IOrderService
    {
        private readonly Dictionary<string, Order> orders = new();
        private static int created;

        public Order? Find(string id) => orders.TryGetValue(id, out var o) ? o : null;

        public string Describe(string? id)
        {
            ArgumentNullException.ThrowIfNull(id);
            var order = Find(id) ?? throw new KeyNotFoundException(id);
            var lines = order.Lines?.Where(l => l.Count > 0).ToList() ?? new List<Line>();
            foreach (var line in lines)
            {
                switch (line.Sku)
                {
                    case null:
                        continue;
                    case "x":
                        break;
                    default:
                        created++;
                        break;
                }
            }
            try
            {
                using var scope = Begin();
                return order?.Customer?.Name!.Trim() ?? $"order {id}";
            }
            catch (InvalidOperationException e) when (e.Message != null)
            {
                return e.Message;
            }
            finally
            {
                created--;
            }
        }

        public int Count { get { return orders.Count; } set { created = value; } }

        private IDisposable Begin() => new Scope();
    }
}
"#;

#[test]
fn every_body_verifies_and_signatures_are_read() {
    let tree = tx0_csharp::parse(FILE.as_bytes());
    let lowered = Lowered::new(&tree);
    let paths: Vec<&str> = lowered.bodies.iter().map(|b| b.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "OrderService.Find",
            "OrderService.Describe",
            "OrderService.Count.get",
            "OrderService.Count.set",
            "OrderService.Begin"
        ]
    );
    for b in &lowered.bodies {
        tx0_ir::verify(&b.body).unwrap_or_else(|e| panic!("{}: {e:?}", b.path));
        assert_eq!(b.body.func.package.as_ref(), "Shop.Orders");
    }
    let find = &lowered.bodies[0].signature;
    assert_eq!(find.ret, Declared::Nullable);
    assert_eq!(find.params, [Declared::NonNull]);
    assert_eq!(find.context, NullableContext::Enabled);
    assert_eq!(lowered.bodies[1].signature.params, [Declared::Nullable]);
}

#[test]
fn conditional_access_does_not_dereference_on_the_null_side() {
    let tree = tx0_csharp::parse(b"class C { int F(D d) { return d?.X ?? 0; } }");
    let lowered = Lowered::new(&tree);
    let dump = lowered.bodies[0].body.dump();
    assert!(dump.contains("eq"), "{dump}");
    // The field is read in a block that the null test leads to only on its other side.
    assert!(dump.matches("load").count() == 1, "{dump}");
}

#[test]
fn any_prefix_of_a_file_lowers_without_panicking() {
    let bytes = FILE.as_bytes();
    for end in (0..bytes.len()).step_by(7) {
        let tree = tx0_csharp::parse(&bytes[..end]);
        for b in Lowered::new(&tree).bodies {
            tx0_ir::verify(&b.body).unwrap_or_else(|e| panic!("prefix {end}, {}: {e:?}", b.path));
        }
    }
}
