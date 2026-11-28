use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{FUNCTION_DECL, NAME};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, calls, string_value};

/// A call of a function that PHP 5.4 to PHP 8 removed, such as `each`, `create_function`,
/// the `mysql_*` and `ereg*` families, `mcrypt_*` or `money_format`: on a current PHP the
/// call is a fatal error. A file that declares a function of the same name, or asks
/// `function_exists` about it, provides a replacement and is left alone.
pub(crate) struct RemovedFunction(RuleInfo);

impl RemovedFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "removed-function",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a function is called that current PHP versions no longer have",
        ))
    }
}

const REMOVED: [&str; 30] = [
    "each",
    "create_function",
    "ereg",
    "eregi",
    "ereg_replace",
    "eregi_replace",
    "split",
    "spliti",
    "sql_regcase",
    "money_format",
    "convert_cyr_string",
    "hebrevc",
    "restore_include_path",
    "get_magic_quotes_gpc",
    "get_magic_quotes_runtime",
    "set_magic_quotes_runtime",
    "magic_quotes_runtime",
    "fgetss",
    "gzgetss",
    "image2wbmp",
    "png2wbmp",
    "jpeg2wbmp",
    "ezmlm_hash",
    "call_user_method",
    "call_user_method_array",
    "set_socket_blocking",
    "mysql_db_query",
    "read_exif_data",
    "mbsplit",
    "mbereg",
];

/// The functions of the `mysql` extension, removed in PHP 7.
const MYSQL: [&str; 48] = [
    "mysql_affected_rows",
    "mysql_client_encoding",
    "mysql_close",
    "mysql_connect",
    "mysql_create_db",
    "mysql_data_seek",
    "mysql_db_name",
    "mysql_db_query",
    "mysql_drop_db",
    "mysql_errno",
    "mysql_error",
    "mysql_escape_string",
    "mysql_fetch_array",
    "mysql_fetch_assoc",
    "mysql_fetch_field",
    "mysql_fetch_lengths",
    "mysql_fetch_object",
    "mysql_fetch_row",
    "mysql_field_flags",
    "mysql_field_len",
    "mysql_field_name",
    "mysql_field_seek",
    "mysql_field_table",
    "mysql_field_type",
    "mysql_free_result",
    "mysql_get_client_info",
    "mysql_get_host_info",
    "mysql_get_proto_info",
    "mysql_get_server_info",
    "mysql_info",
    "mysql_insert_id",
    "mysql_list_dbs",
    "mysql_list_fields",
    "mysql_list_processes",
    "mysql_list_tables",
    "mysql_num_fields",
    "mysql_num_rows",
    "mysql_pconnect",
    "mysql_ping",
    "mysql_query",
    "mysql_real_escape_string",
    "mysql_result",
    "mysql_select_db",
    "mysql_set_charset",
    "mysql_stat",
    "mysql_tablename",
    "mysql_thread_id",
    "mysql_unbuffered_query",
];

/// More removed functions with the version that removed them.
const MORE: [(&str, &str); 24] = [
    ("is_real", "8.0"),
    ("ldap_sort", "8.0"),
    ("gmp_random", "8.0"),
    ("mbregex_encoding", "8.0"),
    ("mbereg_replace", "8.0"),
    ("mberegi", "8.0"),
    ("mberegi_replace", "8.0"),
    ("mbereg_match", "8.0"),
    ("mbereg_search", "8.0"),
    ("xmlrpc_encode", "8.0"),
    ("xmlrpc_decode", "8.0"),
    ("wddx_serialize_value", "7.4"),
    ("wddx_deserialize", "7.4"),
    ("recode_string", "7.4"),
    ("session_register", "5.4"),
    ("session_unregister", "5.4"),
    ("session_is_registered", "5.4"),
    ("import_request_variables", "5.4"),
    ("define_syslog_variables", "5.4"),
    ("php_logo_guid", "5.5"),
    ("zend_logo_guid", "5.5"),
    ("datefmt_set_timezone_id", "7.0"),
    ("imagepsbbox", "7.0"),
    ("imagepstext", "7.0"),
];

/// The version that removed the function.
fn removed_in(name: &str) -> Option<&'static str> {
    if let Some((_, version)) = MORE.iter().find(|(n, _)| *n == name) {
        return Some(version);
    }
    if MYSQL.contains(&name) {
        return Some("7.0");
    }
    if name.starts_with("mcrypt_") || name.starts_with("mdecrypt_") {
        return Some("7.2");
    }
    if !REMOVED.contains(&name) {
        return None;
    }
    Some(match name {
        "ereg"
        | "eregi"
        | "ereg_replace"
        | "eregi_replace"
        | "split"
        | "spliti"
        | "sql_regcase"
        | "call_user_method"
        | "call_user_method_array"
        | "set_socket_blocking"
        | "set_magic_quotes_runtime"
        | "magic_quotes_runtime"
        | "mysql_db_query"
        | "mbsplit"
        | "mbereg" => "7.0",
        _ => "8.0",
    })
}

impl Rule for RemovedFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let declared: Vec<String> = cx
            .nodes_of(FUNCTION_DECL)
            .filter_map(|f| f.child(NAME))
            .map(|n| String::from_utf8_lossy(n.text()).to_ascii_lowercase())
            .collect();
        let found: Vec<Call<'_>> = calls(cx).collect();
        let checked: Vec<String> = found
            .iter()
            .filter(|c| c.name() == "function_exists" || c.name() == "is_callable")
            .filter_map(|c| c.arg(0).and_then(string_value))
            .map(|s| s.trim_start_matches('\\').to_ascii_lowercase())
            .collect();
        for call in &found {
            let name = call.name();
            let Some(version) = removed_in(name) else { continue };
            if declared.iter().any(|d| d == name) || checked.iter().any(|c| c == name) {
                continue;
            }
            let name = name.to_owned();
            cx.report(call.node, format!("`{name}` was removed in PHP {version}"))
                .note("the call fails on current PHP versions")
                .emit();
        }
    }
}
