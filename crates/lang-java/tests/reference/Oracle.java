// Reports, for each file path read from standard input, whether the Java compiler's parser
// finds syntax errors in it, and the shape of the tree it builds. Prints one line per file:
// `1` or `0`, a tab, the path, a tab, the first error message, a tab, and the shape.
//
// The shape lists declarations, statements, expressions and patterns in preorder, each as
// its kind in the compiler's terms followed by its children in parentheses. Names, types,
// modifiers and annotations are left out, so that the shape depends only on how the parser
// grouped the code. With TX0_SHAPE_HASH set, the shape is replaced by its 64-bit FNV-1a
// hash in hexadecimal, which keeps the output small for large corpora.
//
// Run with the source launcher of JDK 25 or later:
//
//   java --add-modules jdk.compiler \
//        --add-exports jdk.compiler/com.sun.tools.javac.tree=ALL-UNNAMED \
//        --add-exports jdk.compiler/com.sun.tools.javac.code=ALL-UNNAMED Oracle.java

import com.sun.source.tree.*;
import com.sun.source.util.JavacTask;
import com.sun.source.util.TreeScanner;
import com.sun.tools.javac.code.Flags;
import com.sun.tools.javac.tree.JCTree;
import java.io.*;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import javax.tools.*;

public class Oracle {
    static final int BATCH = 100;

    public static void main(String[] args) throws IOException {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        boolean hash = System.getenv("TX0_SHAPE_HASH") != null;
        BufferedReader in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
        PrintStream out = new PrintStream(new BufferedOutputStream(new FileOutputStream(FileDescriptor.out)), false, StandardCharsets.UTF_8);
        List<String> batch = new ArrayList<>();
        String line;
        while ((line = in.readLine()) != null) {
            if (line.isEmpty()) continue;
            batch.add(line);
            if (batch.size() == BATCH) {
                run(compiler, batch, hash, out);
                batch.clear();
            }
        }
        run(compiler, batch, hash, out);
        out.flush();
    }

    /** A source file read from a path, named so that the compiler reads it as Java. */
    static final class Source extends SimpleJavaFileObject {
        final String path;
        final String text;

        Source(int index, String path, String text) {
            super(URI.create("string:///f" + index + "/" + simpleName(path)), Kind.SOURCE);
            this.path = path;
            this.text = text;
        }

        static String simpleName(String path) {
            String name = Paths.get(path).getFileName().toString();
            return name.endsWith(".java") ? name : name + ".java";
        }

        @Override
        public CharSequence getCharContent(boolean ignoreEncodingErrors) {
            return text;
        }
    }

    static void run(JavaCompiler compiler, List<String> paths, boolean hash, PrintStream out) throws IOException {
        if (paths.isEmpty()) return;
        List<Source> sources = new ArrayList<>();
        for (int i = 0; i < paths.size(); i++) {
            String text = new String(Files.readAllBytes(Paths.get(paths.get(i))), StandardCharsets.UTF_8);
            sources.add(new Source(i, paths.get(i), text));
        }
        Map<URI, String> firstError = new HashMap<>();
        DiagnosticListener<JavaFileObject> listener = d -> {
            if (d.getKind() == Diagnostic.Kind.ERROR && d.getSource() != null) {
                firstError.putIfAbsent(d.getSource().toUri(), d.getLineNumber() + ":" + d.getColumnNumber() + ": " + d.getMessage(Locale.ROOT).replaceAll("\\s+", " "));
            }
        };
        List<String> options = List.of("--enable-preview", "--source", "25", "-proc:none", "-Xlint:none", "-nowarn");
        JavacTask task = (JavacTask) compiler.getTask(null, null, listener, options, null, sources);
        Map<URI, CompilationUnitTree> units = new HashMap<>();
        for (CompilationUnitTree unit : task.parse()) {
            units.put(unit.getSourceFile().toUri(), unit);
        }
        for (Source source : sources) {
            String error = firstError.get(source.toUri());
            CompilationUnitTree unit = units.get(source.toUri());
            String shape = "";
            if (unit != null) {
                Shape scanner = new Shape();
                scanner.scan(unit, null);
                shape = scanner.out.toString();
                if (hash) shape = fnv(shape);
            }
            out.println((error != null ? "1" : "0") + "\t" + source.path + "\t" + (error != null ? error : "") + "\t" + shape);
        }
    }

    static String fnv(String text) {
        long hash = 0xcbf29ce484222325L;
        for (byte b : text.getBytes(StandardCharsets.UTF_8)) {
            hash ^= (b & 0xff);
            hash *= 0x100000001b3L;
        }
        return String.format("%016x", hash);
    }

    static final class Shape extends TreeScanner<Void, Void> {
        final StringBuilder out = new StringBuilder();

        void open(String kind) {
            out.append(kind).append('(');
        }

        void close() {
            out.append(')');
        }

        @Override
        public Void scan(Tree tree, Void unused) {
            if (tree == null) return null;
            switch (tree.getKind()) {
                case ANNOTATION, TYPE_ANNOTATION, MODIFIERS, PRIMITIVE_TYPE, ARRAY_TYPE, PARAMETERIZED_TYPE,
                     UNION_TYPE, INTERSECTION_TYPE, UNBOUNDED_WILDCARD, EXTENDS_WILDCARD, SUPER_WILDCARD,
                     TYPE_PARAMETER, ANNOTATED_TYPE -> {
                    return null;
                }
                case IDENTIFIER, MEMBER_SELECT, COMPILATION_UNIT, ERRONEOUS -> {
                    return tree.accept(this, null);
                }
                default -> {
                    // The members of a compact source file are wrapped in an implicit
                    // class; its node is not written, its members are.
                    if (tree instanceof JCTree.JCClassDecl decl && (decl.mods.flags & Flags.IMPLICIT_CLASS) != 0) {
                        scan(decl.getMembers(), null);
                        return null;
                    }
                    // An enum constant is a variable initialized with an instance of the enum.
                    if (tree instanceof JCTree.JCVariableDecl decl && (decl.mods.flags & Flags.ENUM) != 0
                            && decl.getInitializer() instanceof NewClassTree init) {
                        open("ENUM_CONSTANT");
                        scan(init.getArguments(), null);
                        scan(init.getClassBody(), null);
                        close();
                        return null;
                    }
                    String kind = tree.getKind().name();
                    if (kind.endsWith("_LITERAL")) {
                        open("LITERAL");
                        close();
                        return null;
                    }
                    open(kind);
                    tree.accept(this, null);
                    close();
                    return null;
                }
            }
        }

        @Override
        public Void visitMethod(MethodTree node, Void unused) {
            scan(node.getReceiverParameter(), null);
            for (VariableTree param : node.getParameters()) {
                // A compact constructor gets the record components as parameters.
                if ((((JCTree.JCVariableDecl) param).mods.flags & Flags.GENERATED_MEMBER) == 0) {
                    scan(param, null);
                }
            }
            scan(node.getDefaultValue(), null);
            scan(node.getBody(), null);
            return null;
        }

        @Override
        public Void visitCase(CaseTree node, Void unused) {
            scan(node.getLabels(), null);
            scan(node.getGuard(), null);
            if (node.getCaseKind() == CaseTree.CaseKind.RULE) {
                scan(node.getBody(), null);
            } else {
                scan(node.getStatements(), null);
            }
            return null;
        }

        @Override
        public Void visitNewClass(NewClassTree node, Void unused) {
            scan(node.getEnclosingExpression(), null);
            scan(node.getArguments(), null);
            scan(node.getClassBody(), null);
            return null;
        }

        @Override
        public Void visitMethodInvocation(MethodInvocationTree node, Void unused) {
            scan(node.getMethodSelect(), null);
            scan(node.getArguments(), null);
            return null;
        }

        @Override
        public Void visitMemberReference(MemberReferenceTree node, Void unused) {
            scan(node.getQualifierExpression(), null);
            return null;
        }

        @Override
        public Void visitInstanceOf(InstanceOfTree node, Void unused) {
            scan(node.getExpression(), null);
            if (node.getPattern() != null) {
                scan(node.getPattern(), null);
            }
            return null;
        }

        @Override
        public Void visitNewArray(NewArrayTree node, Void unused) {
            scan(node.getDimensions(), null);
            scan(node.getInitializers(), null);
            return null;
        }
    }
}
