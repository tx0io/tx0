#!/usr/bin/env kotlin

import java.io.File

plugins {
    kotlin("jvm") version "2.2.0"
    id("org.example.plugin")
}

val greeting = "hello"
println(greeting)

dependencies {
    implementation(libs.coroutines)
    testImplementation(kotlin("test"))
}

tasks.register("hello") {
    doLast { println(File(".").absolutePath) }
}

fun helper(): Int = 42
set("key", helper())
