mod common;

use common::example;

#[test]
fn django_pickle_sessions() {
    example(
        "django-pickle-sessions",
        r#"
SESSION_ENGINE = "django.contrib.sessions.backends.signed_cookies"
SESSION_SERIALIZER = "django.contrib.sessions.serializers.PickleSerializer"  # want "sessions are stored as pickles, so a forged session runs code on the server"


def configure(settings):
    SESSION_SERIALIZER = "django.contrib.sessions.serializers.PickleSerializer"
    return SESSION_SERIALIZER
"#,
    );
    example(
        "django-pickle-sessions",
        r#"
SESSION_SERIALIZER = "django.contrib.sessions.serializers.JSONSerializer"
"#,
    );
}
