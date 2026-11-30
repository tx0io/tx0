mod common;

use common::{example, project_example};

#[test]
fn obsolete_tls_version() {
    example(
        "obsolete-tls-version",
        r#"
using System.Net;
using System.Security.Authentication;

class Transport
{
    void Configure()
    {
        ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls11; // want "`Tls11` is an obsolete protocol version"
        var modern = SslProtocols.Tls12;
    }
}
"#,
    );
}
#[test]
fn predictable_random_secret() {
    example(
        "predictable-random-secret",
        r#"
using System;

class Accounts
{
    string ResetToken()
    {
        var rng = new Random(); // want "`System.Random` is predictable, but `ResetToken` suggests a secret"
        return rng.Next().ToString();
    }

    int Dice() => new Random().Next(6);
}
"#,
    );
}
#[test]
fn xml_resolver_enabled() {
    example(
        "xml-resolver-enabled",
        r#"
using System.Xml;

class Reader
{
    void Load(string text)
    {
        var doc = new XmlDocument();
        doc.XmlResolver = new XmlUrlResolver(); // want "an `XmlUrlResolver` lets the document load external resources"
        doc.LoadXml(text);
        var safe = new XmlDocument();
        safe.XmlResolver = null;
    }
}
"#,
    );
}
#[test]
fn xpath_from_strings() {
    example(
        "xpath-from-strings",
        r#"
using System.Xml;

class Users
{
    XmlNode Find(XmlDocument doc, string name)
    {
        var all = doc.SelectNodes("/users/user");
        return doc.SelectSingleNode("/users/user[@name='" + name + "']"); // want "the XPath query of `SelectSingleNode` is built from values"
    }
}
"#,
    );
}
#[test]
fn ldap_filter_from_strings() {
    example(
        "ldap-filter-from-strings",
        r#"
using System.DirectoryServices;

class Directory
{
    void Find(DirectorySearcher searcher, string user)
    {
        searcher.Filter = "(uid=" + user + ")"; // want "the LDAP filter is built from values"
        searcher.Filter = "(objectClass=user)";
    }
}
"#,
    );
}
#[test]
fn regex_without_timeout() {
    example(
        "regex-without-timeout",
        r#"
using System;
using System.Text.RegularExpressions;

class Search
{
    bool Find(string input, string pattern)
    {
        var fixedOne = new Regex("^a+$");
        var risky = new Regex(pattern); // want "a regular expression with a variable pattern has no timeout"
        var bounded = new Regex(pattern, RegexOptions.None, TimeSpan.FromSeconds(1));
        return Regex.IsMatch(input, pattern); // want "a regular expression with a variable pattern has no timeout"
    }
}
"#,
    );
}
#[test]
fn cors_any_origin() {
    example(
        "cors-any-origin",
        r#"
using Microsoft.AspNetCore.Cors.Infrastructure;

class Startup
{
    void Configure(CorsPolicyBuilder policy)
    {
        policy.AllowAnyOrigin(); // want "every origin may read the responses"
        policy.WithOrigins("https://app.example.com");
    }
}
"#,
    );
}
#[test]
fn antiforgery_disabled() {
    example(
        "antiforgery-disabled",
        r#"
using Microsoft.AspNetCore.Mvc;

class AccountController : Controller
{
    [HttpPost]
    [IgnoreAntiforgeryToken] // want "the antiforgery check is switched off here"
    public IActionResult Delete(int id) => Ok();
}
"#,
    );
}
#[test]
fn request_validation_disabled() {
    example(
        "request-validation-disabled",
        r#"
using System.Web.Mvc;

class CommentsController : Controller
{
    [ValidateInput(false)] // want "request validation is switched off here"
    public ActionResult Post(string text) => View();
}
"#,
    );
}
#[test]
fn raw_html_from_value() {
    example(
        "raw-html-from-value",
        r#"
using Microsoft.AspNetCore.Html;

class Widgets
{
    object Show(string bio) => new HtmlString(bio); // want "a value is written as raw HTML without encoding"

    object Fixed() => new HtmlString("<br/>");
}
"#,
    );
}
#[test]
fn token_validation_disabled() {
    example(
        "token-validation-disabled",
        r#"
using Microsoft.IdentityModel.Tokens;

class Auth
{
    TokenValidationParameters Make() => new TokenValidationParameters
    {
        ValidateIssuer = true,
        ValidateLifetime = false, // want "`ValidateLifetime` is switched off"
    };
}
"#,
    );
}
#[test]
fn predictable_temp_file() {
    example(
        "predictable-temp-file",
        r#"
using System.IO;

class Export
{
    string Target() => Path.GetTempFileName(); // want "`Path.GetTempFileName` creates a predictable file in a shared directory"
}
"#,
    );
}
#[test]
fn assembly_loaded_from_path() {
    example(
        "assembly-loaded-from-path",
        r#"
using System.Reflection;

class Plugins
{
    Assembly Load(string path) => Assembly.LoadFrom(path); // want "`Assembly.LoadFrom` loads code from a file path"
}
"#,
    );
}
#[test]
fn rsa_pkcs1_encryption() {
    example(
        "rsa-pkcs1-encryption",
        r#"
using System.Security.Cryptography;

class Envelope
{
    byte[] Seal(RSA rsa, byte[] data) => rsa.Encrypt(data, RSAEncryptionPadding.Pkcs1); // want "RSA encryption with PKCS#1 v1.5 padding"

    byte[] Safe(RSA rsa, byte[] data) => rsa.Encrypt(data, RSAEncryptionPadding.OaepSHA256);
}
"#,
    );
}
#[test]
fn constant_initialization_vector() {
    example(
        "constant-initialization-vector",
        r#"
using System.Security.Cryptography;
using System.Text;

class Vault
{
    void Setup(Aes aes)
    {
        aes.IV = new byte[16]; // want "the initialization vector is a constant"
        aes.IV = Encoding.UTF8.GetBytes("0123456789abcdef"); // want "the initialization vector is a constant"
        aes.GenerateIV();
    }
}
"#,
    );
}
#[test]
fn literal_crypto_key() {
    example(
        "literal-crypto-key",
        r#"
using System.Security.Cryptography;
using System.Text;

class Signer
{
    byte[] Sign(byte[] data, byte[] key)
    {
        using var mac = new HMACSHA256(Encoding.UTF8.GetBytes("super-secret-key")); // want "the key is made from a literal in the code"
        using var good = new HMACSHA256(key);
        return mac.ComputeHash(data);
    }
}
"#,
    );
}
#[test]
fn unguarded_developer_exception_page() {
    example(
        "unguarded-developer-exception-page",
        r#"
using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;

class Startup
{
    void Configure(IApplicationBuilder app, IWebHostEnvironment env)
    {
        app.UseDeveloperExceptionPage(); // want "`UseDeveloperExceptionPage` is enabled in every environment"
        if (env.IsDevelopment())
        {
            app.UseDeveloperExceptionPage();
        }
    }
}
"#,
    );
}
#[test]
fn exception_details_in_response() {
    example(
        "exception-details-in-response",
        r#"
using System;
using Microsoft.AspNetCore.Mvc;

class OrdersController : ControllerBase
{
    IActionResult Get()
    {
        try
        {
            return Ok(Load());
        }
        catch (Exception ex)
        {
            return BadRequest(ex.ToString()); // want "`BadRequest` sends the exception's details to the client"
        }
    }

    object Load() => null;
}
"#,
    );
}
#[test]
fn request_size_unlimited() {
    example(
        "request-size-unlimited",
        r#"
using Microsoft.AspNetCore.Mvc;

class UploadController : Controller
{
    [DisableRequestSizeLimit] // want "the request size limit is removed"
    public IActionResult Upload() => Ok();
}
"#,
    );
}
#[test]
fn weak_cookie_policy() {
    example(
        "weak-cookie-policy",
        r#"
using Microsoft.AspNetCore.Http;

class Cookies
{
    void Set(CookieBuilder cookie)
    {
        cookie.SecurePolicy = CookieSecurePolicy.None; // want "`CookieSecurePolicy.None` weakens the protection of every cookie"
        cookie.SecurePolicy = CookieSecurePolicy.Always;
    }
}
"#,
    );
}
#[test]
fn archive_entry_path_traversal() {
    example(
        "archive-entry-path-traversal",
        r#"
using System.IO;
using System.IO.Compression;

class Unpacker
{
    void Extract(ZipArchive archive, string target)
    {
        foreach (var entry in archive.Entries)
        {
            entry.ExtractToFile(Path.Combine(target, entry.FullName)); // want "the entry name may lead outside the target directory"
        }
    }
}
"#,
    );
}
#[test]
fn key_derivation_default_hash() {
    example(
        "key-derivation-default-hash",
        r#"
using System.Security.Cryptography;

class Passwords
{
    byte[] Derive(string password, byte[] salt)
    {
        var weak = new Rfc2898DeriveBytes(password, salt, 100000); // want "`Rfc2898DeriveBytes` uses SHA-1 without an explicit hash algorithm"
        var strong = new Rfc2898DeriveBytes(password, salt, 100000, HashAlgorithmName.SHA256);
        return strong.GetBytes(32);
    }
}
"#,
    );
}
#[test]
fn dsa_signature() {
    example(
        "dsa-signature",
        r#"
using System.Security.Cryptography;

class Signatures
{
    void Make()
    {
        using var dsa = DSA.Create(); // want "DSA is no longer approved for signatures"
        using var ecdsa = ECDsa.Create();
    }
}
"#,
    );
}
#[test]
fn open_redirect() {
    project_example(
        "open-redirect",
        &[(
            "Controllers/AccountController.cs",
            r#"
using Microsoft.AspNetCore.Mvc;

class AccountController : Controller
{
    public IActionResult Login(string returnUrl)
    {
        return Redirect(returnUrl); // want "input reaches a redirect target through `Controller.Redirect`"
    }

    public IActionResult Back(string returnUrl)
    {
        if (Url.IsLocalUrl(returnUrl))
        {
            return Redirect(returnUrl);
        }
        return RedirectToAction("Index");
    }

    public IActionResult Home(int page)
    {
        return Redirect("/home?page=" + page);
    }
}
"#,
        )],
    );
}
#[test]
fn revocation_check_disabled() {
    example(
        "revocation-check-disabled",
        r#"
using System.Security.Cryptography.X509Certificates;

class Chains
{
    void Build(X509Chain chain)
    {
        chain.ChainPolicy.RevocationMode = X509RevocationMode.NoCheck; // want "certificates are not checked for revocation"
        chain.ChainPolicy.RevocationMode = X509RevocationMode.Online;
    }
}
"#,
    );
}
#[test]
fn world_writable_file_mode() {
    example(
        "world-writable-file-mode",
        r#"
using System.IO;

class Files
{
    void Share(string path)
    {
        File.SetUnixFileMode(path, UnixFileMode.UserRead | UnixFileMode.OtherWrite); // want "every user may write to this file"
    }
}
"#,
    );
}

#[test]
fn constant_password_salt() {
    example(
        "constant-password-salt",
        r#"
using System.Security.Cryptography;
using System.Text;

class Hasher
{
    private static readonly byte[] Pepper = { 1, 2, 3, 4, 5, 6, 7, 8 };

    byte[] Fixed(string password)
    {
        using var kdf = new Rfc2898DeriveBytes(password, Encoding.UTF8.GetBytes("salty"), 100000, HashAlgorithmName.SHA256); // want "the salt of this password hash is fixed in the code"
        return kdf.GetBytes(32);
    }

    byte[] Zeroed(string password) => Rfc2898DeriveBytes.Pbkdf2(password, new byte[16], 100000, HashAlgorithmName.SHA256, 32); // want "the salt of this password hash is fixed in the code"

    byte[] Field(string password) => Rfc2898DeriveBytes.Pbkdf2(password, Pepper, 100000, HashAlgorithmName.SHA256, 32); // want "the salt of this password hash is fixed in the code"

    byte[] Random(string password)
    {
        byte[] salt = new byte[16];
        RandomNumberGenerator.Fill(salt);
        return Rfc2898DeriveBytes.Pbkdf2(password, salt, 100000, HashAlgorithmName.SHA256, 32);
    }

    byte[] Sized(string password)
    {
        using var kdf = new Rfc2898DeriveBytes(password, 16, 100000, HashAlgorithmName.SHA256);
        return kdf.GetBytes(32);
    }

    byte[] Given(string password, byte[] salt) => Rfc2898DeriveBytes.Pbkdf2(password, salt, 100000, HashAlgorithmName.SHA256, 32);
}
"#,
    );
}

#[test]
fn empty_database_password() {
    example(
        "empty-database-password",
        r#"
class Settings
{
    string Main = "Server=db.local;Database=shop;User Id=sa;Password=;"; // want "this connection string logs in with an empty password"
    string Other = "Host=pg;Username=app;Pwd="; // want "this connection string logs in with an empty password"
    string Windows = "Server=db.local;Database=shop;Integrated Security=true;Password=;";
    string Full = "Server=db.local;Database=shop;User Id=app;Password=secret;";
    string Text = "Password=;";
}
"#,
    );
}

#[test]
fn ldap_anonymous_bind() {
    example(
        "ldap-anonymous-bind",
        r#"
using System.DirectoryServices;
using System.DirectoryServices.Protocols;

class Directory
{
    DirectoryEntry Open(string path)
    {
        var entry = new DirectoryEntry(path);
        entry.AuthenticationType = AuthenticationTypes.None; // want "the directory connection does not authenticate"
        return new DirectoryEntry(path, null, null, AuthenticationTypes.Anonymous); // want "the directory connection binds anonymously"
    }

    void Bind(LdapConnection connection)
    {
        connection.AuthType = AuthType.Basic; // want "the directory connection sends the password in clear text"
        connection.AuthType = AuthType.Negotiate;
        var entry = new DirectoryEntry("LDAP://dc", "u", "p", AuthenticationTypes.Secure);
    }
}
"#,
    );
}

#[test]
fn transfer_without_tls() {
    example(
        "transfer-without-tls",
        r#"
using System.Net.Mail;
using MailKit.Security;

class Mailer
{
    void Send(SmtpClient client, bool tls)
    {
        client.EnableSsl = false; // want "the transfer is set to run without TLS"
        var other = new SmtpClient("mail") { EnableSsl = false }; // want "the transfer is set to run without TLS"
        client.EnableSsl = true;
        client.EnableSsl = tls;
        var options = SecureSocketOptions.None; // want "the mail connection is set to run without TLS"
        var chosen = tls ? SecureSocketOptions.StartTls : SecureSocketOptions.None;
    }
}
"#,
    );
}

#[test]
fn permissive_content_security_policy() {
    example(
        "permissive-content-security-policy",
        r#"
using Microsoft.AspNetCore.Http;

class Headers
{
    void Apply(HttpResponse response)
    {
        response.Headers["Content-Security-Policy"] = "default-src 'self'; script-src 'self' 'unsafe-inline'"; // want "the policy allows `'unsafe-inline'` for scripts"
        response.Headers["Content-Security-Policy"] = "default-src 'self' 'unsafe-eval'"; // want "the policy allows `'unsafe-eval'` for scripts"
        response.Headers["Content-Security-Policy"] = "default-src 'self'; style-src 'self' 'unsafe-inline'";
        response.Headers["Content-Security-Policy"] = "script-src 'self' 'nonce-abc123' 'unsafe-inline'";
        response.Headers["Content-Security-Policy"] = "default-src 'self'";
    }
}
"#,
    );
}

#[test]
fn constant_aead_nonce() {
    example(
        "constant-aead-nonce",
        r#"
using System.Security.Cryptography;

class Sealer
{
    private static readonly byte[] Fixed = { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11 };

    void Seal(AesGcm aes, byte[] plain, byte[] cipher, byte[] tag)
    {
        aes.Encrypt(new byte[12], plain, cipher, tag); // want "the nonce of this encryption is fixed in the code, so it repeats"
        aes.Encrypt(Fixed, plain, cipher, tag); // want "the nonce of this encryption is fixed in the code, so it repeats"
        var nonce = new byte[12];
        RandomNumberGenerator.Fill(nonce);
        aes.Encrypt(nonce, plain, cipher, tag);
    }
}
"#,
    );
}

#[test]
fn forwarded_headers_from_any_proxy() {
    example(
        "forwarded-headers-from-any-proxy",
        r#"
using System.Net;
using Microsoft.AspNetCore.Builder;

class Startup
{
    void Configure(ForwardedHeadersOptions options)
    {
        options.KnownNetworks.Clear(); // want "clearing `KnownNetworks` makes forwarded headers trusted from any sender"
        options.KnownProxies.Clear(); // want "clearing `KnownProxies` makes forwarded headers trusted from any sender"
        options.KnownProxies.Add(IPAddress.Parse("10.0.0.1"));
        options.ForwardedHeaders.ToString();
    }
}
"#,
    );
}

#[test]
fn https_metadata_not_required() {
    example(
        "https-metadata-not-required",
        r#"
using Microsoft.AspNetCore.Authentication.JwtBearer;
using Microsoft.Extensions.Hosting;

class Auth
{
    void Configure(JwtBearerOptions options, IHostEnvironment env)
    {
        options.RequireHttpsMetadata = false; // want "the issuer's signing keys may be fetched over plain HTTP"
        if (env.IsDevelopment())
        {
            options.RequireHttpsMetadata = false;
        }
        options.RequireHttpsMetadata = true;
        options.RequireHttpsMetadata = !env.IsDevelopment();
    }
}
"#,
    );
}
