use tx0_rule::Context;

use crate::syntax::{calls, provided_functions};

rule! {
    /// `utf8_encode($s)`, `strftime('%Y')`, `curl_close($ch)`: PHP marks these functions as
    /// deprecated, prints a deprecation notice on every call and removes them in a later
    /// version. The message names the version that deprecated the function and what to
    /// use instead. A file that declares a function of the same name, or asks
    /// `function_exists` about it, provides its own and is left alone.
    DeprecatedFunction,
    "deprecated-function",
    Recommended,
    Warning,
    ["maintainability"],
    "a function is called that PHP has deprecated",
}

/// Deprecated functions: name, the version that deprecated it, and what to use instead.
const DEPRECATED: [(&str, &str, &str); 46] = [
    ("libxml_disable_entity_loader", "8.0", "nothing: external entities are off by default"),
    ("zip_open", "8.0", "`ZipArchive`"),
    ("zip_read", "8.0", "`ZipArchive`"),
    ("zip_close", "8.0", "`ZipArchive`"),
    ("zip_entry_open", "8.0", "`ZipArchive`"),
    ("zip_entry_read", "8.0", "`ZipArchive`"),
    ("zip_entry_close", "8.0", "`ZipArchive`"),
    ("zip_entry_name", "8.0", "`ZipArchive`"),
    ("zip_entry_filesize", "8.0", "`ZipArchive`"),
    ("openssl_pkey_free", "8.0", "nothing: keys are freed with their object"),
    ("openssl_free_key", "8.0", "nothing: keys are freed with their object"),
    ("openssl_x509_free", "8.0", "nothing: certificates are freed with their object"),
    ("shmop_close", "8.0", "nothing: segments are freed with their object"),
    ("enchant_broker_free", "8.0", "`unset()`"),
    ("enchant_broker_free_dict", "8.0", "`unset()`"),
    ("enchant_broker_set_dict_path", "8.0", "the broker's defaults"),
    ("enchant_broker_get_dict_path", "8.0", "the broker's defaults"),
    ("enchant_dict_add_to_personal", "8.0", "`enchant_dict_add`"),
    ("enchant_dict_is_in_session", "8.0", "`enchant_dict_is_added`"),
    ("pg_errormessage", "8.0", "`pg_last_error`"),
    ("pg_numrows", "8.0", "`pg_num_rows`"),
    ("pg_numfields", "8.0", "`pg_num_fields`"),
    ("pg_cmdtuples", "8.0", "`pg_affected_rows`"),
    ("pg_fieldname", "8.0", "`pg_field_name`"),
    ("pg_freeresult", "8.0", "`pg_free_result`"),
    ("strftime", "8.1", "`date` or `IntlDateFormatter`"),
    ("gmstrftime", "8.1", "`gmdate` or `IntlDateFormatter`"),
    ("strptime", "8.1", "`date_parse_from_format` or `IntlDateFormatter::parse`"),
    ("date_sunrise", "8.1", "`date_sun_info`"),
    ("date_sunset", "8.1", "`date_sun_info`"),
    ("mhash", "8.1", "`hash`"),
    ("mhash_count", "8.1", "`hash_algos`"),
    ("mhash_get_hash_name", "8.1", "`hash_algos`"),
    ("mhash_get_block_size", "8.1", "`hash`"),
    ("mhash_keygen_s2k", "8.1", "`hash_pbkdf2`"),
    ("odbc_result_all", "8.1", "a loop over `odbc_fetch_array`"),
    ("utf8_encode", "8.2", "`mb_convert_encoding($s, 'UTF-8', 'ISO-8859-1')`"),
    ("utf8_decode", "8.2", "`mb_convert_encoding($s, 'ISO-8859-1', 'UTF-8')`"),
    ("assert_options", "8.3", "the `zend.assertions` and `assert.exception` settings"),
    ("mysqli_ping", "8.4", "nothing: reconnecting is no longer supported"),
    ("mysqli_kill", "8.4", "a `KILL CONNECTION` query"),
    ("mysqli_refresh", "8.4", "`FLUSH` queries"),
    ("lcg_value", "8.4", "`random_int` or `Random\\Randomizer::getFloat`"),
    ("curl_close", "8.5", "nothing: the handle is closed with its object"),
    ("finfo_close", "8.5", "nothing: the object is freed when unused"),
    ("xml_parser_free", "8.5", "nothing: the parser is freed with its object"),
];

/// More that PHP 8.4 and 8.5 deprecated.
const MORE: [(&str, &str, &str); 4] = [
    ("mysqli_execute", "8.4", "`mysqli_stmt_execute`"),
    ("xml_set_object", "8.4", "callbacks that are closures or callables"),
    ("curl_share_close", "8.5", "nothing: the handle is closed with its object"),
    ("imagedestroy", "8.5", "nothing: the image is freed with its object"),
];

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    let mut provided: Option<Vec<String>> = None;
    for call in calls(cx) {
        let Some(&(name, version, instead)) =
            DEPRECATED.iter().chain(MORE.iter()).find(|(name, _, _)| *name == call.name())
        else {
            continue;
        };
        let provided = provided.get_or_insert_with(|| provided_functions(cx));
        if provided.iter().any(|p| p == name) {
            continue;
        }
        found.push((call.node, name, version, instead));
    }
    for (node, name, version, instead) in found {
        cx.report(node, format!("`{name}` is deprecated since PHP {version}"))
            .note(format!("use {instead}"))
            .emit();
    }
}
