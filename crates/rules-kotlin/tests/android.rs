mod common;

use common::example;

#[test]
fn toast_not_shown() {
    example(
        "toast-not-shown",
        r#"
fun saved(context: Context) {
    Toast.makeText(context, "Saved", Toast.LENGTH_SHORT) // want "the toast is made but never shown"
    Toast.makeText(context, "Saved", Toast.LENGTH_SHORT).show()
    val toast = Toast.makeText(context, "Later", Toast.LENGTH_LONG)
    toast.show()
}
"#,
    );
}

#[test]
fn preferences_edit_not_applied() {
    example(
        "preferences-edit-not-applied",
        r#"
fun remember(prefs: SharedPreferences) {
    prefs.edit().putBoolean("seen", true) // want "the preference changes are never applied"
    prefs.edit().putBoolean("seen", true).apply()
    prefs.edit().remove("old").commit()
    prefs.edit { putBoolean("seen", true) }
    val editor = prefs.edit()
}
"#,
    );
}

#[test]
fn fragment_transaction_not_committed() {
    example(
        "fragment-transaction-not-committed",
        r#"
fun show(manager: FragmentManager, screen: Fragment) {
    manager.beginTransaction().replace(R.id.content, screen) // want "the fragment transaction is never committed"
    manager.beginTransaction().replace(R.id.content, screen).commit()
    manager.beginTransaction().add(screen, "tag").commitAllowingStateLoss()
}
"#,
    );
}

#[test]
fn static_context_reference() {
    example(
        "static-context-reference",
        r#"
import android.widget.TextView
import com.example.vault.CipherView

class App : Application() {
    companion object {
        lateinit var activity: MainActivity // want "`activity` keeps a `MainActivity`"
        var context: Context? = null // want "`context` keeps a `Context`"
        var model: ViewModel? = null
        var ref: WeakReference<Activity>? = null
    }
}

object Holder {
    var view: TextView? = null // want "`view` keeps a `TextView`"
}

class Screen {
    var view: View? = null
}

object Registry {
    lateinit var applicationContext: Context
    val CipherList.cipherView: CipherView get() = first()
    val current: Context get() = App.instance
    private val injected: Context by inject()
    val model: CipherView = CipherView()
}
"#,
    );
}

#[test]
fn handler_without_looper() {
    example(
        "handler-without-looper",
        r#"
import android.os.Handler
import android.os.Looper

fun handlers() {
    val a = Handler() // want "the handler takes the looper"
    val b = Handler(Looper.getMainLooper())
}
"#,
    );
}

#[test]
fn async_task() {
    example(
        "async-task",
        r#"
class Loader : AsyncTask<String, Unit, String>() { // want "`AsyncTask` is deprecated"
    override fun doInBackground(vararg params: String): String = params.first()
}
"#,
    );
}

#[test]
fn date_format_without_locale() {
    example(
        "date-format-without-locale",
        r#"
import java.text.SimpleDateFormat
import java.util.Locale

val machine = SimpleDateFormat("yyyy-MM-dd") // want "the date format uses the default locale"
val fixed = SimpleDateFormat("yyyy-MM-dd", Locale.ROOT)
"#,
    );
}

#[test]
fn notify_data_set_changed() {
    example(
        "notify-data-set-changed",
        r#"
fun update(adapter: Adapter, position: Int) {
    adapter.notifyDataSetChanged() // want "every item is rebound"
    adapter.notifyItemChanged(position)
}
"#,
    );
}

#[test]
fn wake_lock_without_timeout() {
    example(
        "wake-lock-without-timeout",
        r#"
fun work(wakeLock: PowerManager.WakeLock, semaphore: java.util.concurrent.Semaphore) {
    wakeLock.acquire() // want "the wake lock is held until released"
    wakeLock.acquire(10_000)
    semaphore.acquire()
}
"#,
    );
}

#[test]
fn fragment_view_observed_with_fragment() {
    example(
        "fragment-view-observed-with-fragment",
        r#"
class ProfileFragment : Fragment() {
    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        model.name.observe(this) { show(it) } // want "observing with the fragment as owner outlives its view"
        model.name.observe(viewLifecycleOwner) { show(it) }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        model.name.observe(this) { show(it) }
    }
}
"#,
    );
}

#[test]
fn receiver_without_export_flag() {
    example(
        "receiver-without-export-flag",
        r#"
fun listen(context: Context, receiver: BroadcastReceiver, filter: IntentFilter) {
    context.registerReceiver(receiver, filter) // want "the receiver is registered without `RECEIVER_EXPORTED` or `RECEIVER_NOT_EXPORTED`"
    context.registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED)
    ContextCompat.registerReceiver(context, receiver, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
    LocalBroadcastManager.getInstance(context).registerReceiver(receiver, filter)
}
"#,
    );
}

#[test]
fn allocation_in_draw() {
    example(
        "allocation-in-draw",
        r#"
class Chart(context: Context) : View(context) {
    private val paint = Paint()

    override fun onDraw(canvas: Canvas) {
        val bounds = Rect() // want "a new `Rect` is created on every frame"
        canvas.drawRect(bounds, Paint()) // want "a new `Paint` is created on every frame"
        canvas.drawRect(bounds, paint)
    }

    fun setup() {
        val p = Paint()
    }
}
"#,
    );
}

#[test]
fn typed_array_not_recycled() {
    example(
        "typed-array-not-recycled",
        r#"
class Badge(context: Context, attrs: AttributeSet) : View(context, attrs) {
    init {
        val a = context.obtainStyledAttributes(attrs, R.styleable.Badge) // want "the `TypedArray` is never recycled"
        color = a.getColor(R.styleable.Badge_color, 0)
    }

    fun read(attrs: AttributeSet) {
        val a = context.obtainStyledAttributes(attrs, R.styleable.Badge)
        color = a.getColor(R.styleable.Badge_color, 0)
        a.recycle()
    }
}
"#,
    );
}

#[test]
fn inflate_without_parent() {
    example(
        "inflate-without-parent",
        r#"
fun row(inflater: LayoutInflater, parent: ViewGroup): View {
    val a = inflater.inflate(R.layout.row, null) // want "the layout is inflated without its parent"
    return inflater.inflate(R.layout.row, parent, false)
}
"#,
    );
}

#[test]
fn preferences_commit_unused_result() {
    example(
        "preferences-commit-unused-result",
        r#"
fun save(prefs: SharedPreferences) {
    prefs.edit().putString("name", "x").commit() // want "`commit()` blocks for a disk write whose result is ignored"
    val ok = prefs.edit().putInt("n", 1).commit()
    prefs.edit().putInt("n", 2).apply()
    transaction.commit()
}
"#,
    );
}

#[test]
fn android_fixes() {
    use common::fixed;
    use tx0_diagnostics::Applicability::{Safe, Unsafe};
    let (text, applicabilities) = fixed(
        "toast-not-shown",
        "fun f(c: Context) {\n    Toast.makeText(c, \"Saved\", Toast.LENGTH_SHORT).setGravity(0, 0, 0)\n    Toast.makeText(c, \"Done\", Toast.LENGTH_LONG)\n}\n",
    );
    assert_eq!(
        text,
        "fun f(c: Context) {\n    Toast.makeText(c, \"Saved\", Toast.LENGTH_SHORT).setGravity(0, 0, 0).show()\n    Toast.makeText(c, \"Done\", Toast.LENGTH_LONG).show()\n}\n"
    );
    assert_eq!(applicabilities, [Safe, Safe]);
    let (text, applicabilities) = fixed(
        "pending-intent-without-mutability",
        "fun f(c: Context, i: Intent) {\n    PendingIntent.getActivity(c, 0, i, 0)\n    PendingIntent.getBroadcast(c, 0, i, PendingIntent.FLAG_UPDATE_CURRENT)\n}\n",
    );
    assert_eq!(
        text,
        "fun f(c: Context, i: Intent) {\n    PendingIntent.getActivity(c, 0, i, PendingIntent.FLAG_IMMUTABLE)\n    PendingIntent.getBroadcast(c, 0, i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)\n}\n"
    );
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}

#[test]
fn debuggable_release_build() {
    use tx0_rule::testing::{Setup, check_example_as};
    let rule = common::rule("debuggable-release-build");
    let pack = tx0_kotlin_rules::pack_with(Vec::new());
    let setup = Setup { path: "app/build.gradle.kts", ..Setup::default() };
    check_example_as(
        &pack,
        rule.as_ref(),
        r#"
android {
    buildTypes {
        release {
            isMinifyEnabled = true
            isDebuggable = true // want "the release build is debuggable"
        }
        getByName("staging") {
            isDebuggable = true
        }
        debug {
            isDebuggable = true
        }
    }
}

android.buildTypes.getByName("release") {
    isJniDebuggable = true // want "the release build is debuggable"
}
"#,
        &setup,
    );
    let sample = Setup { path: "samples/demo-app/build.gradle.kts", ..Setup::default() };
    check_example_as(
        &pack,
        rule.as_ref(),
        "android { buildTypes { release { isDebuggable = true } } }\n",
        &sample,
    );
    let other = Setup { path: "src/main/kotlin/Config.kt", ..Setup::default() };
    check_example_as(
        &pack,
        rule.as_ref(),
        "fun release(block: () -> Unit) {}\nfun f() { release { isDebuggable = true } }\n",
        &other,
    );
}
