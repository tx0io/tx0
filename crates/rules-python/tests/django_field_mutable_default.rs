mod common;

use common::example;

#[test]
fn django_field_mutable_default() {
    example(
        "django-field-mutable-default",
        r#"
from django.contrib.postgres.fields import ArrayField
from django.db import models


class Review(models.Model):
    data = models.JSONField(default={})  # want "every instance of the model shares this one object as its default"
    tags = ArrayField(models.CharField(max_length=20), default=[])  # want "every instance of the model shares this one object as its default"
    extra = models.JSONField(default=dict)
    title = models.CharField(max_length=20, default="")
    other = CustomField(default={})
"#,
    );
}
