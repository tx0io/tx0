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

    @OptIn(DelicateCoroutinesApi::class)
    fun fireAndForget(file: String) {
        GlobalScope.launch { send(file) }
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
    example(
        "global-scope-coroutine",
        r#"
import kotlinx.coroutines.*

class Sync {
    @OptIn(DelicateCoroutinesApi::class)
    fun start() {
        GlobalScope.launch { println("meant") }
    }

    fun other() {
        GlobalScope.launch { println("not opted in") } // want "`GlobalScope.launch` starts a coroutine"
    }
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

#[test]
fn synchronized_suspend_function() {
    example(
        "synchronized-suspend-function",
        r#"
class Store {
    @Synchronized
    suspend fun save() { // want "`@Synchronized` does not hold its lock across the suspensions"
        delay(10)
    }

    @Synchronized
    fun load() {}

    suspend fun clear() {}
}
"#,
    );
}

#[test]
fn async_awaited_at_once() {
    example(
        "async-awaited-at-once",
        r#"
suspend fun load(scope: CoroutineScope): Int {
    val a = scope.async { fetch() }.await() // want "the `async` coroutine is awaited at once"
    val b = scope.async { fetch() }
    val c = scope.async { fetch() }
    return a + b.await() + c.await()
}
"#,
    );
}

#[test]
fn run_catching_in_coroutine() {
    example(
        "run-catching-in-coroutine",
        r#"
suspend fun load(): Result<Int> {
    return runCatching { fetch() } // want "`runCatching` in a coroutine also catches its cancellation"
}

fun parse(text: String): Result<Int> = runCatching { text.toInt() }
"#,
    );
}

#[test]
fn unconfined_dispatcher() {
    example(
        "unconfined-dispatcher",
        r#"
fun start(scope: CoroutineScope) {
    scope.launch(Dispatchers.Unconfined) { work() } // want "`Dispatchers.Unconfined` leaves the thread"
    scope.launch(Dispatchers.Default) { work() }
}
"#,
    );
}

#[test]
fn dedicated_thread_context() {
    example(
        "dedicated-thread-context",
        r#"
val worker = newSingleThreadContext("worker") // want "`newSingleThreadContext` creates threads"
val pool = newFixedThreadPoolContext(4, "pool") // want "`newFixedThreadPoolContext` creates threads"
val shared = Dispatchers.IO.limitedParallelism(4)
"#,
    );
}

#[test]
fn deprecated_coroutine_test_api() {
    example(
        "deprecated-coroutine-test-api",
        r#"
class ClockTest {
    private val dispatcher = TestCoroutineDispatcher() // want "`TestCoroutineDispatcher` is deprecated in favour of `StandardTestDispatcher`"

    @Test
    fun ticks() = runBlockingTest { // want "`runBlockingTest` is deprecated in favour of `runTest`"
        advanceTimeBy(1000)
    }

    @Test
    fun ticksNow() = runTest { advanceTimeBy(1000) }
}
"#,
    );
}

#[test]
fn lock_without_finally() {
    example(
        "lock-without-finally",
        r#"
class Counter {
    private val lock = ReentrantLock()
    private var count = 0

    fun add() {
        lock.lock() // want "`lock.lock()` is not followed by a `try` that unlocks in `finally`"
        count++
        lock.unlock()
    }

    fun addSafely() {
        lock.lock()
        try {
            count++
        } finally {
            lock.unlock()
        }
    }

    fun take() {
        lock.lock()
    }

    fun addWith() = lock.withLock { count++ }
}
"#,
    );
}

#[test]
fn atomic_read_then_write() {
    example(
        "atomic-read-then-write",
        r#"
class Stats {
    private val hits = AtomicInteger()
    private val misses = AtomicInteger()

    fun hit() {
        hits.set(hits.get() + 1) // want "`hits` is read and written in two steps"
        misses.set(hits.get())
        hits.incrementAndGet()
    }
}
"#,
    );
}

#[test]
fn exposed_mutable_state_holder() {
    example(
        "exposed-mutable-state-holder",
        r#"
class ProfileViewModel : ViewModel() {
    val state = MutableStateFlow(0) // want "the public `state` is a `MutableStateFlow` that any caller can write"
    val events: MutableSharedFlow<String> = MutableSharedFlow() // want "the public `events` is a `MutableSharedFlow`"
    private val _name = MutableLiveData<String>()
    val name: LiveData<String> = _name

    fun load() {
        val local = MutableStateFlow(1)
    }
}
"#,
    );
}

#[test]
fn suspend_without_calls() {
    example(
        "suspend-without-calls",
        r#"
class Repository(private val items: List<Int>) {
    suspend fun size(): Int { // want "`size` is `suspend` but calls nothing that could suspend"
        return 42
    }

    suspend fun first(): Int = load()

    override suspend fun count(): Int = 3

    suspend fun drain(channel: ReceiveChannel<Int>) {
        for (item in channel) {}
    }
}
"#,
    );
}

#[test]
fn lock_on_literal() {
    example(
        "lock-on-literal",
        r#"
private val lock = Any()

fun update() {
    synchronized("cache") { work() } // want "is shared with all code that uses the same literal"
    synchronized(1) { work() } // want "`1` is shared with all code"
    synchronized(lock) { work() }
}
"#,
    );
}

#[test]
fn interrupt_status_lost() {
    example(
        "interrupt-status-lost",
        r#"
fun pause(ms: Long) {
    try {
        Thread.sleep(ms)
    } catch (e: InterruptedException) { // want "the interrupt request is dropped"
        log(e)
    }
    try {
        Thread.sleep(ms)
    } catch (e: InterruptedException) {
        Thread.currentThread().interrupt()
    }
    try {
        Thread.sleep(ms)
    } catch (e: InterruptedException) {
        throw IllegalStateException(e)
    }
}
"#,
    );
}

#[test]
fn executor_never_shut_down() {
    example(
        "executor-never-shut-down",
        r#"
fun run(tasks: List<Runnable>) {
    val pool = Executors.newFixedThreadPool(4) // want "the executor `pool` is never shut down"
    tasks.forEach { pool.submit(it) }
    val other = Executors.newCachedThreadPool()
    tasks.forEach { other.submit(it) }
    other.shutdown()
    val handed = Executors.newSingleThreadExecutor()
    keep(handed)
}
"#,
    );
}

#[test]
fn concurrent_map_check_then_put() {
    example(
        "concurrent-map-check-then-put",
        r#"
class Cache {
    private val entries = ConcurrentHashMap<String, Int>()
    private val plain = HashMap<String, Int>()

    fun remember(key: String, value: Int) {
        if (!entries.containsKey(key)) { // want "another thread can put the key between `containsKey` and the write to `entries`"
            entries[key] = value
        }
        if (!entries.containsKey(key)) entries.put(key, value) // want "another thread can put the key"
        if (!plain.containsKey(key)) plain[key] = value
        entries.putIfAbsent(key, value)
    }
}
"#,
    );
}

#[test]
fn shared_date_format() {
    example(
        "shared-date-format",
        r##"
object Dates {
    val format = SimpleDateFormat("yyyy-MM-dd", Locale.ROOT) // want "the `SimpleDateFormat` in `format` is shared between threads"
}

private val money = DecimalFormat("#.00") // want "the `DecimalFormat` in `money` is shared"

class Report {
    private val local = SimpleDateFormat("yyyy", Locale.ROOT)
}
"##,
    );
}

#[test]
fn run_blocking_on_main_thread() {
    example(
        "run-blocking-on-main-thread",
        r#"
import android.os.Bundle
import androidx.annotation.MainThread
import kotlinx.coroutines.runBlocking

class MainActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val user = runBlocking { repository.load() } // want "`runBlocking` in `onCreate` of a `AppCompatActivity` blocks the main thread"
        settings.let { runBlocking { it.save(user) } } // want "blocks the main thread"
        thread { runBlocking { repository.load() } }
        executor.execute { runBlocking { repository.load() } }
    }

    fun helper() = runBlocking { repository.load() }
}

class Sync : IntentService("sync") {
    override fun onHandleIntent(intent: Intent?) {
        runBlocking { repository.sync() }
    }
}

class Monitor : BroadcastReceiver(), VpnCallbacks {
    override fun onVpnStarted() {
        runBlocking { repository.sync() }
    }
}

@Preview
@Composable
fun SamplePreview() {
    val items = runBlocking { repository.load() }
}

class Push : FirebaseMessagingService() {
    override fun onMessageReceived(message: RemoteMessage) {
        runBlocking { repository.sync() }
    }
}

@MainThread
fun refresh() {
    runBlocking { repository.load() } // want "`runBlocking` in a `@MainThread` function"
}

fun background() {
    runBlocking { repository.load() }
}
"#,
    );
}

#[test]
fn flow_collected_without_lifecycle() {
    example(
        "flow-collected-without-lifecycle",
        r#"
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle

class ProfileFragment : Fragment() {
    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        viewLifecycleOwner.lifecycleScope.launch {
            viewModel.state.collect { render(it) } // want "the flow is collected in `lifecycleScope` and keeps running while the screen is stopped"
        }
        lifecycleScope.launch {
            launch { viewModel.events.collectLatest { show(it) } } // want "keeps running while the screen is stopped"
        }
        viewModel.state.onEach { render(it) }.launchIn(viewLifecycleOwner.lifecycleScope) // want "`launchIn(lifecycleScope)` keeps collecting"
        viewLifecycleOwner.lifecycleScope.launch {
            viewLifecycleOwner.repeatOnLifecycle(Lifecycle.State.STARTED) {
                viewModel.state.collect { render(it) }
            }
        }
        viewModel.state.flowWithLifecycle(lifecycle).onEach { render(it) }.launchIn(lifecycleScope)
        lifecycleScope.launch {
            val first = viewModel.state.first()
            render(first)
        }
        lifecycleScope.launch {
            button.setOnClickListener { scope.launch { other.collect { } } }
        }
    }
}

class Repository(private val scope: CoroutineScope) {
    fun start() {
        scope.launch { source.collect { save(it) } }
    }
}
"#,
    );
}
