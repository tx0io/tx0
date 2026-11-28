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
