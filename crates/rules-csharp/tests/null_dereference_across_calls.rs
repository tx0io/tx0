mod common;

use common::example;

#[test]
fn results_of_methods_that_return_null() {
    example(
        "null-dereference-across-calls",
        r#"
using System;
using System.Collections.Generic;
using System.Threading.Tasks;

namespace Shop;

public class UserService
{
    private readonly Dictionary<string, User> users = new();

    public User? Find(string id)
    {
        if (users.TryGetValue(id, out var user))
        {
            return user;
        }
        return null;
    }

    public string NameOf(string id)
    {
        return Find(id).Name; // want "`UserService.Find(...)` can return `null`"
    }

    public string Conditional(string id)
    {
        return Find(id)?.Name ?? "";
    }

    public string Checked(string id)
    {
        var user = Find(id);
        if (user is null)
        {
            throw new ArgumentException(id);
        }
        return user.Name;
    }

    public string Pattern(string id)
    {
        if (Find(id) is User u)
        {
            return u.Name;
        }
        return "";
    }

    public string Forgiven(string id)
    {
        return Find(id)!.Name;
    }

    public string Home()
    {
        return Environment.GetEnvironmentVariable("HOME").Trim(); // want "`Environment.GetEnvironmentVariable(...)` can return `null`"
    }

    public string HomeChecked()
    {
        var home = Environment.GetEnvironmentVariable("HOME");
        if (string.IsNullOrEmpty(home))
        {
            return "/";
        }
        return home.Trim();
    }

    public async Task<User?> LoadAsync(string id)
    {
        await Task.Delay(1);
        return null;
    }

    public async Task<string> LoadName(string id)
    {
        var user = await LoadAsync(id);
        return user.Name; // want "`UserService.LoadAsync(...)` can return `null`"
    }

    public Task<User?> Pending(string id)
    {
        var task = LoadAsync(id);
        task.ConfigureAwait(false);
        return task;
    }
}

public class User
{
    public string Name { get; set; } = "";
}
"#,
    );
}

#[test]
fn null_passed_to_a_parameter_that_is_dereferenced() {
    example(
        "null-dereference-across-calls",
        r#"
namespace Shop;

public static class Text
{
    public static int Size(string text)
    {
        return text.Trim().Length;
    }

    public static int Caller()
    {
        return Size(null); // want "`null` is passed to `Text.Size`"
    }

    public static int Guarded(string text)
    {
        if (text == null)
        {
            return 0;
        }
        return text.Length;
    }

    public static int CallerGuarded()
    {
        return Guarded(null);
    }
}
"#,
    );
}

#[test]
fn overloads_nullable_values_and_iterators() {
    example(
        "null-dereference-across-calls",
        r"
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

public class Images
{
    public Info Get(int type, int index)
    {
        if (type == 0)
        {
            return null;
        }
        return new Info();
    }

    public Info Get(FileInfo file, int type)
    {
        return new Info();
    }

    public DateTime Modified(FileInfo file)
    {
        return Get(file, 1).Date;
    }

    public static bool Supported(int? width, int? height)
    {
        return width.HasValue && height.GetValueOrDefault() > 0;
    }

    public static bool Caller()
    {
        return Supported(null, null);
    }

    public static bool Sibling(string path, string parent)
    {
        return Path.GetDirectoryName(path.AsSpan()).Equals(parent, StringComparison.Ordinal);
    }

    public static IEnumerable<string> Versions(IEnumerable<Package> packages)
    {
        var package = packages.FirstOrDefault();
        if (package is null)
        {
            yield break;
        }
        foreach (var v in package.Versions)
        {
            yield return v;
        }
    }
}

public class Info
{
    public DateTime Date { get; set; }
}

public class Package
{
    public List<string> Versions { get; set; }
}
",
    );
}

#[test]
fn struct_defaults_and_type_patterns() {
    example(
        "null-dereference-across-calls",
        r#"
using System.Collections.Generic;
using System.Linq;

public struct Trivia
{
    public int Width;
}

public class Comparers
{
    private readonly List<object> _comparers = new List<object>();
    private readonly List<Trivia> _trivia = new List<Trivia>();
    private readonly List<string> _names = new List<string>();

    public string Find(int name)
    {
        var comparer = _comparers.FirstOrDefault(c => c.GetHashCode() == name);
        if (comparer is IComparer<int>)
        {
            return comparer.ToString();
        }
        return "";
    }

    public int Width()
    {
        var t = _trivia.Where(t => t.Width > 0).LastOrDefault();
        return t.Width;
    }

    public string Indent()
    {
        var t = _trivia.LastOrDefault();
        return t == default ? "" : t.ToString();
    }

    public int First()
    {
        return _names.FirstOrDefault().Length; // want "`FirstOrDefault(...)` can return `null`"
    }

    public int Unknown(IEnumerable<KeyValuePair<string, int>> pairs)
    {
        return pairs.FirstOrDefault().Value;
    }
}
"#,
    );
}

#[test]
fn dictionary_entries_and_lookups_that_are_not_reflection() {
    example(
        "null-dereference-across-calls",
        r#"
using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;

public interface IMethod
{
    string Name { get; }
    IMethod MakeGeneric();
}

public interface IType
{
    IMethod GetMethod(Func<IMethod, bool> criteria);
}

public interface IRequest
{
    MethodInfo GetMethod();
}

public class Lookups
{
    private readonly Dictionary<string, string> _names = new Dictionary<string, string>();

    public string Menu(string key)
    {
        var entry = _names.FirstOrDefault(e => e.Key.StartsWith(key));
        return entry.Value ?? "";
    }

    public object Emit(IType type)
    {
        return type.GetMethod(m => m.Name == "Cast").MakeGeneric();
    }

    public bool Generic(IRequest request)
    {
        return request.GetMethod().IsGenericMethod;
    }

    public object Helper()
    {
        return typeof(Lookups).GetMethod("Missing").Invoke(null, null); // want "`GetMethod(...)` can return `null`"
    }
}
"#,
    );
}

#[test]
fn nullable_values_tested_with_has_value() {
    example(
        "null-dereference-across-calls",
        r#"
public struct Rect
{
    public double Width;
}

public class Host
{
    private bool _visible;

    private Rect? Bounds()
    {
        if (!_visible)
        {
            return null;
        }
        return new Rect();
    }

    public double Width()
    {
        var bounds = Bounds();
        if (bounds.HasValue)
        {
            return bounds.Value.Width;
        }
        return 0;
    }

    public double Unchecked()
    {
        var bounds = Bounds();
        return bounds.Value.Width; // want "`Host.Bounds(...)` can return `null`"
    }
}
"#,
    );
}
