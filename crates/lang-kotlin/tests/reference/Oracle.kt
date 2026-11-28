// Reports, for each file path read from standard input, what the Kotlin compiler's parser
// finds in it. Prints one line per file, separated by tabs: the number of syntax errors,
// named functions, classes and objects (object expressions left out), properties and local
// variables (destructuring declarations left out), lambdas and calls, then the path.
//
// Built and run against the compiler's own jar, which holds its parser:
//
//   kotlinc Oracle.kt -cp $KOTLIN_HOME/lib/kotlin-compiler.jar -d oracle.jar
//   java -cp oracle.jar:$KOTLIN_HOME/lib/kotlin-compiler.jar:$KOTLIN_HOME/lib/kotlin-stdlib.jar OracleKt

import com.intellij.openapi.util.Disposer
import com.intellij.psi.PsiElement
import com.intellij.psi.PsiErrorElement
import com.intellij.psi.util.PsiTreeUtil
import org.jetbrains.kotlin.cli.common.CLIConfigurationKeys
import org.jetbrains.kotlin.cli.common.messages.MessageCollector
import org.jetbrains.kotlin.cli.jvm.compiler.EnvironmentConfigFiles
import org.jetbrains.kotlin.cli.jvm.compiler.KotlinCoreEnvironment
import org.jetbrains.kotlin.config.CompilerConfiguration
import org.jetbrains.kotlin.psi.KtCallExpression
import org.jetbrains.kotlin.psi.KtClassOrObject
import org.jetbrains.kotlin.psi.KtLambdaExpression
import org.jetbrains.kotlin.psi.KtNamedFunction
import org.jetbrains.kotlin.psi.KtObjectDeclaration
import org.jetbrains.kotlin.psi.KtProperty
import org.jetbrains.kotlin.psi.KtPsiFactory
import java.io.File

fun <T : PsiElement> count(root: PsiElement, type: Class<T>, keep: (T) -> Boolean = { true }): Int =
    PsiTreeUtil.collectElementsOfType(root, type).count(keep)

fun main() {
    val configuration = CompilerConfiguration()
    configuration.put(CLIConfigurationKeys.MESSAGE_COLLECTOR_KEY, MessageCollector.NONE)
    val environment = KotlinCoreEnvironment.createForProduction(
        Disposer.newDisposable(), configuration, EnvironmentConfigFiles.JVM_CONFIG_FILES,
    )
    val factory = KtPsiFactory(environment.project, false)
    val out = System.out.bufferedWriter()
    for (path in System.`in`.bufferedReader().lineSequence()) {
        if (path.isEmpty()) continue
        val text = File(path).readText().replace("\r\n", "\n").replace('\r', '\n')
        val file = factory.createPhysicalFile(File(path).name, text)
        val counts = listOf(
            count(file, PsiErrorElement::class.java),
            count(file, KtNamedFunction::class.java) { it.name != null },
            count(file, KtClassOrObject::class.java) { !(it is KtObjectDeclaration && it.isObjectLiteral()) },
            count(file, KtProperty::class.java),
            count(file, KtLambdaExpression::class.java),
            count(file, KtCallExpression::class.java),
        )
        out.write(counts.joinToString("\t") + "\t" + path + "\n")
    }
    out.flush()
}
