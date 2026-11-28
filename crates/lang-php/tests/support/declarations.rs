//! Declarations counted by the PHP-Parser library, as a reference for the declarations
//! found here: functions, methods, closures, arrow functions, classes, anonymous
//! classes, interfaces, traits and enums.
//!
//! The library's `lib` directory comes from `TX0_PHP_PARSER`; the PHP binary is the one
//! of `support::php`. Files the library cannot parse are left out.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tx0_php::kind::*;
use tx0_syntax::SyntaxTree;

/// The kinds counted, in the order of the counts.
pub(crate) const NAMES: [&str; 9] = [
    "function",
    "method",
    "closure",
    "arrow function",
    "class",
    "anonymous class",
    "interface",
    "trait",
    "enum",
];

const COUNTER: &str = r#"
spl_autoload_register(function ($class) {
    $file = getenv('TX0_PHP_PARSER') . '/' . str_replace('\\', '/', $class) . '.php';
    if (is_file($file)) { require $file; }
});
use PhpParser\{Node, NodeTraverser, NodeVisitorAbstract, ParserFactory};
class Counter extends NodeVisitorAbstract {
    public array $n = [0, 0, 0, 0, 0, 0, 0, 0, 0];
    public function enterNode(Node $node) {
        if ($node instanceof Node\Stmt\Function_) $this->n[0]++;
        elseif ($node instanceof Node\Stmt\ClassMethod) $this->n[1]++;
        elseif ($node instanceof Node\Expr\Closure) $this->n[2]++;
        elseif ($node instanceof Node\Expr\ArrowFunction) $this->n[3]++;
        elseif ($node instanceof Node\Stmt\Class_) $this->n[$node->name === null ? 5 : 4]++;
        elseif ($node instanceof Node\Stmt\Interface_) $this->n[6]++;
        elseif ($node instanceof Node\Stmt\Trait_) $this->n[7]++;
        elseif ($node instanceof Node\Stmt\Enum_) $this->n[8]++;
        return null;
    }
}
$parser = (new ParserFactory())->createForNewestSupportedVersion();
foreach (file($argv[1], FILE_IGNORE_NEW_LINES) as $path) {
    try {
        $ast = $parser->parse(file_get_contents($path));
        $traverser = new NodeTraverser();
        $counter = new Counter();
        $traverser->addVisitor($counter);
        $traverser->traverse($ast);
        echo implode(' ', $counter->n), "\n";
    } catch (Throwable $e) {
        echo "skip\n";
    }
}
"#;

/// The library's counts per file, `None` for a file it cannot parse; `None` as a whole if
/// the library or PHP is not available.
pub(crate) fn reference(paths: &[PathBuf], scratch: &Path) -> Option<Vec<Option<[usize; 9]>>> {
    std::env::var_os("TX0_PHP_PARSER")?;
    let list = scratch.join("declarations.txt");
    let names: Vec<String> = paths.iter().map(|path| path.to_string_lossy().into_owned()).collect();
    fs::write(&list, names.join("\n")).expect("write the list of sources");
    let php = std::env::var("TX0_PHP").unwrap_or_else(|_| "php".to_owned());
    let output = Command::new(php)
        .arg("-n")
        .arg("-d")
        .arg("memory_limit=2G")
        .arg("-r")
        .arg(COUNTER)
        .arg(&list)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let counts: Vec<Option<[usize; 9]>> = text
        .lines()
        .map(|line| {
            let numbers: Vec<usize> = line.split(' ').filter_map(|n| n.parse().ok()).collect();
            numbers.try_into().ok()
        })
        .collect();
    (counts.len() == paths.len()).then_some(counts)
}

/// The declarations of a tree, counted as the library counts them.
pub(crate) fn ours(tree: &SyntaxTree) -> [usize; 9] {
    let mut n = [0; 9];
    for node in tree.root().descendants() {
        let index = match node.kind() {
            FUNCTION_DECL => 0,
            METHOD_DECL => 1,
            CLOSURE => 2,
            ARROW_FN => 3,
            CLASS_DECL => 4,
            ANON_CLASS => 5,
            INTERFACE_DECL => 6,
            TRAIT_DECL => 7,
            ENUM_DECL => 8,
            _ => continue,
        };
        n[index] += 1;
    }
    n
}
