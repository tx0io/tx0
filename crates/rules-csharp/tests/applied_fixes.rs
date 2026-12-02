//! The fixes of the C# rules that offer them.

mod fixes;

use fixes::fixed;
use tx0_diagnostics::Applicability::{Safe, Unsafe};

#[test]
fn interpolation_without_holes_fix() {
    let (text, applicabilities) = fixed(
        "interpolation-without-holes",
        "class A { string F() => $\"plain\" + @$\"C:\\dir\" + $\"{{braces}}\"; }\n",
    );
    assert_eq!(text, "class A { string F() => \"plain\" + @\"C:\\dir\" + $\"{{braces}}\"; }\n");
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}

#[test]
fn rethrow_loses_stack_fix() {
    let (text, applicabilities) = fixed(
        "rethrow-loses-stack",
        "class A { void F() { try { G(); } catch (System.Exception e) { Log(e); throw e; } } }\n",
    );
    assert_eq!(text, "class A { void F() { try { G(); } catch (System.Exception e) { Log(e); throw; } } }\n");
    assert_eq!(applicabilities, [Safe]);
}

#[test]
fn doubled_unary_fix() {
    let (text, applicabilities) =
        fixed("doubled-unary", "class A { bool F(bool a, int b) => !!a && ~~b > 0; }\n");
    assert_eq!(text, "class A { bool F(bool a, int b) => a && b > 0; }\n");
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}

#[test]
fn empty_array_allocation_fix() {
    let (text, applicabilities) =
        fixed("empty-array-allocation", "using System;\nclass A { byte[] F() => new byte[0]; }\n");
    assert_eq!(text, "using System;\nclass A { byte[] F() => Array.Empty<byte>(); }\n");
    assert_eq!(applicabilities, [Unsafe]);
    let (text, _) = fixed("empty-array-allocation", "class A { string[] F() => new string[0]; }\n");
    assert_eq!(text, "class A { string[] F() => System.Array.Empty<string>(); }\n");
}

#[test]
fn count_instead_of_any_fix() {
    let (text, applicabilities) = fixed(
        "count-instead-of-any",
        "using System.Linq;\nclass A { bool F(int[] a, int[] b) => a.Count() == 0 || (a ?? b).Count() > 0; }\n",
    );
    assert_eq!(
        text,
        "using System.Linq;\nclass A { bool F(int[] a, int[] b) => !a.Any() || (a ?? b).Any(); }\n"
    );
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}
