mod common;

use common::example;

#[test]
fn global_scope_coroutine() {
    example(
        "global-scope-coroutine",
        r#"
import kotlinx.coroutines.*

class Uploader(private val scope: CoroutineScope) {
    fun upload(file: String) {
        GlobalScope.launch { send(file) } // want "`GlobalScope.launch` starts a coroutine"
        val result = GlobalScope.async { size(file) } // want "`GlobalScope.async` starts"
        scope.launch { send(file) }
        println(GlobalScope.coroutineContext)
    }
}
"#,
    );
    example(
        "global-scope-coroutine",
        r#"
object GlobalScope {
    fun launch(block: () -> Unit) = block()
}

fun start() {
    GlobalScope.launch { println("own object") }
}
"#,
    );
}

#[test]
fn run_blocking_in_coroutine() {
    example(
        "run-blocking-in-coroutine",
        r#"
import kotlinx.coroutines.*

suspend fun load(): Int {
    val cached = runBlocking { fetch() } // want "`runBlocking` inside a coroutine"
    listOf(1).forEach {
        runBlocking { fetch() } // want "`runBlocking` inside a coroutine"
    }
    return cached
}

fun main() {
    runBlocking {
        launch {
            runBlocking { fetch() } // want "`runBlocking` inside a coroutine"
        }
    }
    thread {
        runBlocking { fetch() }
    }
}

fun plain() = runBlocking { fetch() }
"#,
    );
}

#[test]
fn sleep_in_coroutine() {
    example(
        "sleep-in-coroutine",
        r#"
import kotlinx.coroutines.*
import java.util.concurrent.TimeUnit

suspend fun poll() {
    Thread.sleep(100) // want "`Thread.sleep` blocks the thread of the coroutine"
    TimeUnit.SECONDS.sleep(1) // want "`TimeUnit.SECONDS.sleep` blocks"
    delay(100)
}

fun worker(scope: CoroutineScope) {
    scope.launch(Dispatchers.Default) {
        Thread.sleep(10) // want "`Thread.sleep` blocks"
    }
    runBlocking {
        Thread.sleep(10)
    }
    Thread.sleep(10)
}
"#,
    );
}

#[test]
fn suspend_function_returns_flow() {
    example(
        "suspend-function-returns-flow",
        r#"
import kotlinx.coroutines.flow.*

interface Repository {
    suspend fun updates(): Flow<Int> // want "`updates` is `suspend` but returns a `Flow`"
    fun changes(): Flow<Int>
    suspend fun state(): StateFlow<String> // want "returns a `StateFlow`"
    suspend fun current(): Int
}
"#,
    );
}

#[test]
fn suspend_coroutine_scope_extension() {
    example(
        "suspend-coroutine-scope-extension",
        r#"
import kotlinx.coroutines.*

suspend fun CoroutineScope.loadAll() { // want "`loadAll` both suspends and extends `CoroutineScope`"
    launch { }
}

fun CoroutineScope.startAll() = launch { }

suspend fun loadEach() = coroutineScope { launch { } }
"#,
    );
}

#[test]
fn job_passed_to_coroutine_builder() {
    example(
        "job-passed-to-coroutine-builder",
        r#"
import kotlinx.coroutines.*

class Screen {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    fun refresh() {
        scope.launch(Job()) { reload() } // want "`Job()` passed to `launch` replaces the parent job"
        scope.launch(Dispatchers.IO + SupervisorJob()) { reload() } // want "`SupervisorJob()` passed to `launch`"
        scope.launch(Dispatchers.IO) { reload() }
    }

    suspend fun save() = withContext(NonCancellable) { store() }
    suspend fun store() = withContext(context = Job()) { } // want "`Job()` passed to `withContext`"
}
"#,
    );
}

#[test]
fn swallowed_cancellation() {
    example(
        "swallowed-cancellation",
        r#"
import kotlinx.coroutines.CancellationException

suspend fun load() {
    try {
        fetch()
    } catch (e: CancellationException) { // want "a `CancellationException` is caught and not thrown again"
        log(e)
    }
    try {
        fetch()
    } catch (e: CancellationException) {
        cleanup()
        throw e
    }
}
"#,
    );
}

#[test]
fn flow_emits_from_other_context() {
    example(
        "flow-emits-from-other-context",
        r#"
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

fun numbers() = flow {
    withContext(Dispatchers.IO) {
        emit(load()) // want "a `flow` emits from inside `withContext`"
    }
    val value = withContext(Dispatchers.IO) { load() }
    emit(value)
}

fun moved() = flow { emit(load()) }.flowOn(Dispatchers.IO)

fun channel() = channelFlow {
    withContext(Dispatchers.IO) { send(load()) }
}
"#,
    );
}

#[test]
fn throwaway_coroutine_scope() {
    example(
        "throwaway-coroutine-scope",
        r#"
import kotlinx.coroutines.*

class Sync {
    private val scope = CoroutineScope(Dispatchers.IO)

    fun start() {
        CoroutineScope(Dispatchers.IO).launch { work() } // want "`launch` runs in a scope that is created here"
        MainScope().async { work() } // want "`async` runs in a scope that is created here"
        CoroutineScope(coroutineContext).launch { work() }
        scope.launch { work() }
    }
}
"#,
    );
}

#[test]
fn dropped_async_result() {
    example(
        "dropped-async-result",
        r#"
import kotlinx.coroutines.*

suspend fun loadAll() = coroutineScope {
    async { load(1) } // want "the result of `async` is dropped"
    val second = async { load(2) }
    launch { load(3) }
    second.await()
}

fun CoroutineScope.last() {
    val values = listOf(1, 2).map { async { load(it) } }
}
"#,
    );
}

#[test]
fn hardcoded_dispatcher() {
    example(
        "hardcoded-dispatcher",
        r#"
import kotlinx.coroutines.*

class Store(private val io: CoroutineDispatcher) {
    suspend fun read() = withContext(Dispatchers.IO) { load() } // want "`Dispatchers.IO` is fixed here"
    suspend fun write() = withContext(io) { save() }
    fun start(scope: CoroutineScope) = scope.launch(Dispatchers.Default) { work() } // want "`Dispatchers.Default` is fixed here"
    fun ui(scope: CoroutineScope) = scope.launch(Dispatchers.Main) { show() }
}
"#,
    );
}

#[test]
fn lifecycle_launch_when() {
    example(
        "lifecycle-launch-when",
        r#"
class Screen : Fragment() {
    override fun onStart() {
        lifecycleScope.launchWhenStarted { // want "`launchWhenStarted` keeps the work running"
            model.state.collect { render(it) }
        }
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) { model.state.collect { render(it) } }
        }
    }
}
"#,
    );
}

#[test]
fn volatile_compound_update() {
    example(
        "volatile-compound-update",
        r#"
class Counter {
    @Volatile
    private var count = 0
    @Volatile
    private var running = false
    private var plain = 0

    fun hit() {
        count++ // want "the update of the volatile `count` is not atomic"
        this.count += 2 // want "the update of the volatile `count` is not atomic"
        count = 0
        running = true
        plain++
    }
}
"#,
    );
}

#[test]
fn thread_never_started() {
    example(
        "thread-never-started",
        r#"
fun startWorkers() {
    Thread { work() } // want "the thread is created and dropped"
    Thread { work() }.start()
    val worker = Thread(Runnable { work() })
    worker.start()
    thread { work() }
}
"#,
    );
}

#[test]
fn thread_run_instead_of_start() {
    example(
        "thread-run-instead-of-start",
        r#"
fun startWorkers(task: Runnable) {
    Thread { work() }.run() // want "`run()` runs the thread's work on the calling thread"
    val worker = Thread(task)
    worker.run() // want "`run()` runs the thread's work"
    worker.start()
    task.run()
}
"#,
    );
}
