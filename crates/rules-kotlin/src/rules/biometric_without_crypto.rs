use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A biometric prompt answered without a `CryptoObject` only reports that a finger or face
/// matched; the app then decides on its own to unlock. On a rooted or instrumented device
/// that decision is one patched branch away, and nothing ties the success to a key. Passing
/// a `CryptoObject` lets the system unlock a key in the hardware keystore only after the
/// user has authenticated, so the protected data cannot be reached otherwise.
///
/// Reported for `authenticate(promptInfo)` of `androidx.biometric.BiometricPrompt` with one
/// argument, and for the framework `BiometricPrompt.authenticate` with three, when the
/// receiver is named as a prompt and the first argument as prompt information (or, for
/// the framework, as a cancellation signal). Files that
/// import neither are left alone.
pub(crate) struct BiometricWithoutCrypto(RuleInfo);

impl BiometricWithoutCrypto {
    pub(crate) fn new() -> Self {
        Self(info(
            "biometric-without-crypto-object",
            Tier::Strict,
            Level::Warning,
            &["security", "android", "cwe-287"],
            "biometric authentication is requested without a `CryptoObject`, so its success protects no key",
        ))
    }
}

impl Default for BiometricWithoutCrypto {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BiometricWithoutCrypto {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("BiometricPrompt") {
            return;
        }
        let imports = Imports::of(cx);
        let androidx = imports.uses_package("androidx.biometric");
        let framework = imports.uses_package("android.hardware.biometrics");
        if !androidx && !framework {
            return;
        }
        for call in calls_named(cx, &["authenticate"]) {
            let Some(receiver) = call.receiver() else { continue };
            if !call.lambdas().is_empty() {
                continue;
            }
            let without = match call.arg_count() {
                1 => androidx,
                3 => framework,
                _ => false,
            };
            let Some(&first) = call.args().first() else { continue };
            let described = if call.arg_count() == 1 {
                prompt_info(first)
            } else {
                text(unparen(first)).to_ascii_lowercase().contains("cancel")
            };
            if !without || !described || !prompt_like(receiver) {
                continue;
            }
            cx.report(call.node, "biometric authentication without a `CryptoObject` unlocks no key")
                .note("pass a `CryptoObject` with a cipher from a key that requires user authentication")
                .emit();
        }
    }
}

/// Whether the first argument looks like the description of the prompt, `PromptInfo`, by
/// its name or as the result of `build()`, rather than a cipher passed to a function of the
/// project that happens to be called `authenticate`.
fn prompt_info(arg: tx0_syntax::SyntaxNode<'_>) -> bool {
    let written = text(unparen(arg)).to_ascii_lowercase();
    written.contains("info") || written.ends_with(".build()")
}

/// Whether a receiver looks like a biometric prompt: its name or the call that made it
/// mentions `BiometricPrompt` or `prompt`.
fn prompt_like(receiver: tx0_syntax::SyntaxNode<'_>) -> bool {
    let written = text(unparen(receiver)).to_ascii_lowercase();
    written.contains("prompt") || written.contains("biometric")
}
