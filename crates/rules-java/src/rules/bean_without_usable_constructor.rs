use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::annotations_named;
use super::info;
use crate::decl;

/// Spring creates a component through its only constructor, through the one marked
/// `@Autowired`, or else through a constructor without parameters. A component class with
/// several constructors that all take parameters, none of them marked, gives it none of
/// these, and the application context fails to start with an error that no default
/// constructor was found.
///
/// Reported is a class annotated `@Component`, `@Service`, `@Repository`, `@Controller`,
/// `@RestController` or `@Configuration` that declares two or more constructors, all with
/// parameters, none marked `@Autowired` or `@Inject`. Abstract classes and classes with
/// Lombok constructor annotations are left alone.
pub(crate) struct BeanWithoutUsableConstructor(RuleInfo);

impl BeanWithoutUsableConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "bean-without-usable-constructor",
            Tier::Strict,
            Level::Error,
            &["bug"],
            "a Spring component has several constructors with parameters and marks none, so Spring finds no constructor to use",
        ))
    }
}

impl Default for BeanWithoutUsableConstructor {
    fn default() -> Self {
        Self::new()
    }
}

const COMPONENTS: [&str; 6] =
    ["Component", "Service", "Repository", "Controller", "RestController", "Configuration"];

const LOMBOK: [&str; 3] = ["NoArgsConstructor", "AllArgsConstructor", "RequiredArgsConstructor"];

impl Rule for BeanWithoutUsableConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONSTRUCTOR_DECL]).tokens(&[
            "Component",
            "Service",
            "Repository",
            "Controller",
            "RestController",
            "Configuration",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if annotations_named(class, &COMPONENTS).is_empty()
                || decl::has_modifier(class, ABSTRACT_KW)
                || !annotations_named(class, &LOMBOK).is_empty()
            {
                continue;
            }
            let constructors: Vec<_> =
                decl::members(class).filter(|m| m.kind() == CONSTRUCTOR_DECL).collect();
            if constructors.len() < 2
                || constructors.iter().any(|c| {
                    decl::parameters(*c).is_empty()
                        || !annotations_named(*c, &["Autowired", "Inject"]).is_empty()
                })
            {
                continue;
            }
            found.push(class.child(tx0_java::kind::NAME).unwrap_or(class));
        }
        for name in found {
            cx.report(
                name,
                "Spring cannot tell which of these constructors to use and finds none without parameters",
            )
            .note("mark the constructor Spring should use with `@Autowired`")
            .emit();
        }
    }
}
