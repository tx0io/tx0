mod common;

use common::example;

#[test]
fn empty_lifecycle_hook() {
    example(
        "empty-lifecycle-hook",
        r#"
import { Component, OnInit } from "@angular/core";
@Component({ selector: "app-card", template: "" })
export class CardComponent implements OnInit {
  ngOnInit(): void {} // want "`ngOnInit` is empty"
}
"#,
    );
}

#[test]
fn lifecycle_hook_without_interface() {
    example(
        "lifecycle-hook-without-interface",
        r#"
import { Component } from "@angular/core";
@Component({ selector: "app-card", template: "" })
export class CardComponent {
  ngOnInit(): void { // want "`ngOnInit` is defined, but the class does not implement `OnInit`"
    console.info("init");
  }
}
"#,
    );
}

#[test]
fn pipe_missing_interface() {
    example(
        "pipe-missing-interface",
        r#"
import { Pipe } from "@angular/core";
@Pipe({ name: "shout" })
export class ShoutPipe { // want "this pipe does not implement `PipeTransform`"
  transform(value: string): string {
    return value.toUpperCase();
  }
}
"#,
    );
}

#[test]
fn input_public_name_differs() {
    example(
        "input-public-name-differs",
        r#"
import { Component, Input } from "@angular/core";
@Component({ selector: "app-card", template: "" })
export class CardComponent {
  @Input("cardTitle") title = ""; // want "this input is bound under an alias"
  @Input() subtitle = "";
}
"#,
    );
}

#[test]
fn output_public_name_differs() {
    example(
        "output-public-name-differs",
        r#"
import { Component, EventEmitter, Output } from "@angular/core";
@Component({ selector: "app-card", template: "" })
export class CardComponent {
  @Output("picked") pick = new EventEmitter<string>(); // want "this output is bound under an alias"
}
"#,
    );
}

#[test]
fn inputs_metadata_property() {
    example(
        "inputs-metadata-property",
        r#"
import { Component } from "@angular/core";
@Component({ selector: "app-card", template: "", inputs: ["title"] }) // want "inputs are declared in the metadata"
export class CardComponent {
  title = "";
}
"#,
    );
}

#[test]
fn outputs_metadata_property() {
    example(
        "outputs-metadata-property",
        r#"
import { Component, EventEmitter } from "@angular/core";
@Component({ selector: "app-card", template: "", outputs: ["picked"] }) // want "outputs are declared in the metadata"
export class CardComponent {
  picked = new EventEmitter<string>();
}
"#,
    );
}

#[test]
fn output_shadows_dom_event() {
    example(
        "output-shadows-dom-event",
        r#"
import { Component, EventEmitter, Output } from "@angular/core";
@Component({ selector: "app-card", template: "" })
export class CardComponent {
  @Output() click = new EventEmitter<void>(); // want "the output `click` has the name of a native DOM event"
  @Output() picked = new EventEmitter<void>();
}
"#,
    );
}

#[test]
fn output_on_prefix() {
    example(
        "output-on-prefix",
        r#"
import { Component, EventEmitter, Output } from "@angular/core";
@Component({ selector: "app-card", template: "" })
export class CardComponent {
  @Output() onPicked = new EventEmitter<void>(); // want "the output `onPicked` is named like a handler"
}
"#,
    );
}

#[test]
fn lifecycle_hook_in_service() {
    example(
        "lifecycle-hook-in-service",
        r#"
import { Injectable, OnInit } from "@angular/core";
@Injectable({ providedIn: "root" })
export class CartService implements OnInit {
  items: string[] = [];
  ngOnInit(): void { // want "Angular never calls `ngOnInit` on a class decorated with `@Injectable`"
    this.items = [];
  }
}
"#,
    );
}

#[test]
fn non_standalone_component() {
    example(
        "non-standalone-component",
        r#"
import { Component } from "@angular/core";
@Component({ selector: "app-card", template: "", standalone: false }) // want "this class opts out of the standalone architecture"
export class CardComponent {}
"#,
    );
}
