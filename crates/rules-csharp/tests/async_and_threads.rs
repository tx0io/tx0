mod common;

use common::example;

#[test]
fn dropped_delay() {
    example(
        "dropped-delay",
        r#"
using System.Threading.Tasks;

class Poller
{
    async Task Poll()
    {
        Task.Delay(100); // want "the task of `Task.Delay` is dropped, so nothing waits"
        await Task.Delay(100);
    }
}
"#,
    );
}
#[test]
fn unawaited_async_call() {
    example(
        "unawaited-async-call",
        r#"
using System.Threading.Tasks;

class Store
{
    async Task Save()
    {
        WriteAsync(); // want "the task of `WriteAsync` is neither awaited nor kept"
        await WriteAsync();
        _ = WriteAsync();
    }

    void Sync() => WriteAsync();

    Task WriteAsync() => Task.CompletedTask;
}
"#,
    );
    example(
        "unawaited-async-call",
        r#"
using System;
using System.Threading.Tasks;
using NUnit.Framework;

[TestFixture]
public class StoreTests
{
    [Test]
    public async Task Fails()
    {
        Assert.ThrowsAsync<InvalidOperationException>(async () => await LoadAsync());
        Assert.CatchAsync(async () => await LoadAsync());
        LoadAsync(); // want "the task of `LoadAsync` is neither awaited nor kept"
        await Task.Yield();
    }

    Task LoadAsync() => Task.CompletedTask;
}
"#,
    );
}
#[test]
fn async_lambda_as_action() {
    example(
        "async-lambda-as-action",
        r#"
using System.Collections.Generic;
using System.Threading.Tasks;

class Uploads
{
    void Run(List<string> files)
    {
        files.ForEach(async f => await Send(f)); // want "this `async` lambda runs as `async void`; `ForEach` does not wait for it"
        Parallel.ForEach(files, async f => await Send(f)); // want "this `async` lambda runs as `async void`; `ForEach` does not wait for it"
        files.ForEach(f => Send(f).Wait());
    }

    Task Send(string f) => Task.CompletedTask;
}
"#,
    );
}
#[test]
fn async_without_await() {
    example(
        "async-without-await",
        r#"
using System.Threading.Tasks;

class Loader
{
    async Task<int> Count() // want "`Count` is `async` but never awaits"
    {
        return 3;
    }

    async Task<int> Fetch()
    {
        await Task.Yield();
        return 3;
    }

    async Task Each(System.Collections.Generic.IAsyncEnumerable<int> items)
    {
        await foreach (var item in items)
        {
        }
    }
}
"#,
    );
}
#[test]
fn async_suffix_on_sync_method() {
    example(
        "async-suffix-on-sync-method",
        r#"
using System.Threading.Tasks;

class Sender
{
    void SendAsync(string text) // want "`SendAsync` returns `void`, not a task"
    {
    }

    Task PostAsync(string text) => Task.CompletedTask;
}
"#,
    );
}
#[test]
fn task_method_without_async_suffix() {
    example(
        "task-method-without-async-suffix",
        r#"
using System.Threading.Tasks;

class Repository
{
    public Task Save() => Task.CompletedTask; // want "`Save` returns a task but is not named `...Async`"

    public Task LoadAsync() => Task.CompletedTask;
}

class OrdersController
{
    public Task Index() => Task.CompletedTask;
}
"#,
    );
}
#[test]
fn sync_over_async() {
    example(
        "sync-over-async",
        r#"
using System.Threading.Tasks;

class Startup
{
    void Run(Task task)
    {
        task.Wait(); // want "`Wait()` blocks this thread until the task ends"
        Load().GetAwaiter().GetResult(); // want "`GetAwaiter().GetResult()` blocks this thread until the task ends"
    }

    int Count(Task<int> pending, Outcome outcome)
    {
        var total = CountAsync().Result; // want "`.Result` blocks this thread until the task ends"
        outcome.Result = total;
        return total + pending.Result + outcome.Result; // want "`.Result` blocks this thread until the task ends"
    }

    int Fast(Task<int> pending) => pending.IsCompletedSuccessfully ? pending.Result : -1;

    Task<int> Then(Task<int> pending) => pending.ContinueWith(done => done.Result + 1);

    async Task<int> Later(Task<int> pending) => await pending;

    Task Load() => Task.CompletedTask;
    Task<int> CountAsync() => Task.FromResult(1);
}

class Outcome
{
    public int Result { get; set; }
}
"#,
    );
}
#[test]
fn await_without_configure() {
    example(
        "await-without-configure",
        r#"
using System.Threading.Tasks;

class Client
{
    async Task Get(Task inner)
    {
        await inner; // want "this `await` resumes on the captured context"
        await inner.ConfigureAwait(false);
    }
}
"#,
    );
}
#[test]
fn task_without_scheduler() {
    example(
        "task-without-scheduler",
        r#"
using System.Threading.Tasks;

class Jobs
{
    void Run(Task task)
    {
        task.ContinueWith(t => Log()); // want "`ContinueWith` runs on the current scheduler, which depends on the caller"
        task.ContinueWith(t => Log(), TaskScheduler.Default);
        Task.Factory.StartNew(Log); // want "`StartNew` runs on the current scheduler, which depends on the caller"
    }

    void Log() { }
}
"#,
    );
}
#[test]
fn start_new_async_lambda() {
    example(
        "start-new-async-lambda",
        r#"
using System.Threading.Tasks;

class Workers
{
    async Task Run()
    {
        await Task.Factory.StartNew(async () => await Task.Delay(10)); // want "`StartNew` with an `async` lambda gives a task that ends at the first `await`"
        await Task.Factory.StartNew(async () => await Task.Delay(10)).Unwrap();
        await Task.Run(async () => await Task.Delay(10));
    }
}
"#,
    );
}
#[test]
fn lock_on_mutable_field() {
    example(
        "lock-on-mutable-field",
        r#"
class Cache
{
    private object gate = new object();
    private readonly object fixedGate = new object();

    private object stable = new object();

    void Update()
    {
        lock (gate) // want "`gate` is assigned again elsewhere, so the locked object can change"
        {
        }
        lock (stable)
        {
        }
        lock (fixedGate)
        {
        }
    }

    void Reset()
    {
        gate = new object();
    }
}
"#,
    );
}
#[test]
fn double_checked_lock_not_volatile() {
    example(
        "double-checked-lock-not-volatile",
        r#"
class Registry
{
    private static Registry instance;
    private static volatile Registry safe;
    private static readonly object gate = new object();

    static Registry Get()
    {
        if (instance == null)
        {
            lock (gate)
            {
                if (instance == null)
                {
                    instance = new Registry(); // want "`instance` is published by double-checked locking but is not `volatile`"
                }
            }
        }
        if (safe == null)
        {
            lock (gate)
            {
                if (safe == null)
                {
                    safe = new Registry();
                }
            }
        }
        return instance;
    }
}
"#,
    );
}
#[test]
fn static_field_set_by_instance() {
    example(
        "static-field-set-by-instance",
        r#"
class Counter
{
    private static int created;
    private int own;

    public Counter()
    {
        created = 1; // want "the static field `created` is set from instance code"
        own = 2;
    }

    static void Reset()
    {
        created = 0;
    }
}
"#,
    );
}
#[test]
fn unprotected_semaphore_release() {
    example(
        "unprotected-semaphore-release",
        r#"
using System.Threading;
using System.Threading.Tasks;

class Gate
{
    private readonly SemaphoreSlim gate = new SemaphoreSlim(1);

    async Task Run()
    {
        await gate.WaitAsync();
        Work();
        gate.Release(); // want "the semaphore is released outside `finally`"
    }

    async Task Safe()
    {
        await gate.WaitAsync();
        try
        {
            Work();
        }
        finally
        {
            gate.Release();
        }
    }

    void Work() { }
}
"#,
    );
}
#[test]
fn task_returned_from_using() {
    example(
        "task-returned-from-using",
        r#"
using System.IO;
using System.Threading.Tasks;

class Files
{
    Task Copy(string path)
    {
        using (var stream = File.OpenRead(path))
        {
            return stream.CopyToAsync(Stream.Null); // want "the task is returned from inside a `using` or `finally` scope, which ends before the task does"
        }
    }

    async Task CopyAwaited(string path)
    {
        using (var stream = File.OpenRead(path))
        {
            await stream.CopyToAsync(Stream.Null);
        }
    }

    Task Plain(Stream stream) => stream.FlushAsync();
}
"#,
    );
}
#[test]
fn parallel_loop_shared_collection() {
    example(
        "parallel-loop-shared-collection",
        r#"
using System.Collections.Generic;
using System.Threading.Tasks;

class Batch
{
    void Run(int[] items)
    {
        List<int> results = new List<int>();
        Parallel.ForEach(items, i => results.Add(i * 2)); // want "`results` is a `List<int>` changed from several threads at once"
        Parallel.ForEach(items, i =>
        {
            lock (results)
            {
                results.Add(i);
            }
        });
    }
}
"#,
    );
}
#[test]
fn unused_cancellation_token() {
    example(
        "unused-cancellation-token",
        r#"
using System.Threading;
using System.Threading.Tasks;

class Downloader
{
    async Task Get(CancellationToken token) // want "the token `token` is never used"
    {
        await Task.Delay(10);
    }

    async Task Fetch(CancellationToken token)
    {
        await Task.Delay(10, token);
    }
}
"#,
    );
}

#[test]
fn mismatched_unlock() {
    example(
        "mismatched-unlock",
        r#"
using System.Threading;

class Cache
{
    private readonly ReaderWriterLockSlim gate = new ReaderWriterLockSlim();
    private readonly ReaderWriterLockSlim other = new ReaderWriterLockSlim();
    private int value;

    public int Read()
    {
        gate.EnterReadLock();
        try
        {
            return value;
        }
        finally
        {
            gate.ExitWriteLock(); // want "`ExitWriteLock` releases a write lock, but this method took the lock in read mode"
        }
    }

    public void Write(int next)
    {
        gate.EnterWriteLock();
        try
        {
            value = next;
        }
        finally
        {
            gate.ExitWriteLock();
        }
    }

    public void Upgrade(int next)
    {
        gate.EnterUpgradeableReadLock();
        gate.EnterWriteLock();
        value = next;
        gate.ExitWriteLock();
        gate.ExitUpgradeableReadLock();
        other.EnterReadLock();
        other.ExitReadLock();
    }

    public void Release()
    {
        gate.ExitReadLock();
    }
}
"#,
    );
}

#[test]
fn sta_thread_missing() {
    example(
        "sta-thread-missing",
        r#"
using System.Windows.Forms;

static class Program
{
    static void Main() // want "`Main` starts a Windows Forms message loop without `[STAThread]`"
    {
        Application.EnableVisualStyles();
        Application.Run(new Form());
    }
}

static class Tool
{
    [System.STAThread]
    static void Main(string[] args)
    {
        Application.Run(new Form());
    }

    static void Start()
    {
        Application.Run(new Form());
    }
}
"#,
    );
}

#[test]
fn value_task_consumed_twice() {
    example(
        "value-task-consumed-twice",
        r#"
using System.IO;
using System.Threading.Tasks;

class Reader
{
    async Task<int> Twice(Stream stream, byte[] buffer)
    {
        ValueTask<int> read = stream.ReadAsync(buffer);
        int count = await read;
        return count + await read; // want "this `ValueTask` is consumed a second time"
    }

    async Task Looped(Stream stream, byte[] buffer)
    {
        ValueTask<int> read = stream.ReadAsync(buffer);
        for (int i = 0; i < 3; i++)
        {
            await read; // want "this `ValueTask` is consumed on every pass of the loop"
        }
    }

    int Blocking(Stream stream, byte[] buffer)
    {
        ValueTask<int> read = stream.ReadAsync(buffer);
        var first = read.Result;
        return first + read.Result; // want "this `ValueTask` is consumed a second time"
    }

    async Task<int> Once(Stream stream, byte[] buffer)
    {
        ValueTask<int> read = stream.ReadAsync(buffer);
        if (read.IsCompleted)
        {
            return await read;
        }
        else
        {
            return await read;
        }
    }

    async Task<int> AsTaskTwice(Stream stream, byte[] buffer)
    {
        Task<int> read = stream.ReadAsync(buffer).AsTask();
        int count = await read;
        return count + await read;
    }

    async Task Fresh(Stream stream, byte[] buffer)
    {
        ValueTask<int> read = stream.ReadAsync(buffer);
        while (await read > 0)
        {
            read = stream.ReadAsync(buffer);
        }
    }
}
"#,
    );
}
