#![cfg(all(
    feature = "assign",
    feature = "resolve",
    any(feature = "json", feature = "toml")
))]

macro_rules! expansion_tests {
    ($module:ident, $value:ty, $object:ident, $scalar:expr, $limit:expr) => {
        mod $module {
            use jsonptr::Pointer;
            type Value = $value;
            const LIMIT: usize = $limit;

            fn leaf() -> Value {
                $scalar
            }

            fn object(key: &str, value: Value) -> Value {
                Value::$object([(key.to_owned(), value)].into_iter().collect())
            }

            fn empty_object() -> Value {
                Value::$object(Default::default())
            }

            fn nested(depth: usize, mut value: Value, array: bool) -> Value {
                for _ in 0..depth {
                    value = if array {
                        Value::Array(vec![value])
                    } else {
                        object("x", value)
                    };
                }
                value
            }

            #[test]
            fn all_expansion_branches_accept_the_limit() {
                for token in ["/x", "/0", "/-"] {
                    let input = token.repeat(LIMIT);
                    let ptr = Pointer::parse(&input).unwrap();
                    let mut scalar = leaf();
                    assert!(ptr.assign(&mut scalar, leaf()).is_ok());

                    let suffix = token.repeat(LIMIT - 1);
                    let mut obj = empty_object();
                    let input = format!("/missing{suffix}");
                    assert!(Pointer::parse(&input)
                        .unwrap()
                        .assign(&mut obj, leaf())
                        .is_ok());

                    let mut array = Value::Array(vec![]);
                    let input = format!("/-{suffix}");
                    assert!(Pointer::parse(&input)
                        .unwrap()
                        .assign(&mut array, leaf())
                        .is_ok());
                }

                let input: String = (0..LIMIT)
                    .map(|i| if i % 2 == 0 { "/x" } else { "/0" })
                    .collect();
                let mut value = leaf();
                let ptr = Pointer::parse(&input).unwrap();
                ptr.assign(&mut value, leaf()).unwrap();
                assert_eq!(ptr.resolve(&value).unwrap(), &leaf());
            }

            #[test]
            fn over_limit_is_atomic_for_all_expansion_branches() {
                let input = "/x".repeat(LIMIT + 1);
                let mut scalar = leaf();
                let before = scalar.clone();
                assert!(Pointer::parse(&input)
                    .unwrap()
                    .assign(&mut scalar, leaf())
                    .is_err());
                assert_eq!(scalar, before);

                let mut obj = object("untouched", leaf());
                let before = obj.clone();
                let input = format!("/missing{}", "/x".repeat(LIMIT));
                assert!(Pointer::parse(&input)
                    .unwrap()
                    .assign(&mut obj, leaf())
                    .is_err());
                assert_eq!(obj, before);

                for token in ["/1", "/-"] {
                    let mut array = Value::Array(vec![leaf()]);
                    let before = array.clone();
                    let input = format!("{token}{}", "/x".repeat(LIMIT));
                    assert!(Pointer::parse(&input)
                        .unwrap()
                        .assign(&mut array, leaf())
                        .is_err());
                    assert_eq!(array, before);
                }
            }

            #[test]
            fn existing_prefix_counts_toward_the_expansion_limit() {
                let prefix = 16;
                let mut value = nested(prefix, leaf(), false);
                let before = value.clone();
                let input = "/x".repeat(LIMIT + 1);
                assert!(Pointer::parse(&input)
                    .unwrap()
                    .assign(&mut value, leaf())
                    .is_err());
                assert_eq!(value, before);

                let mut value = nested(prefix, empty_object(), false);
                let before = value.clone();
                let input = format!(
                    "{}/missing{}",
                    "/x".repeat(prefix),
                    "/0".repeat(LIMIT - prefix)
                );
                assert!(Pointer::parse(&input)
                    .unwrap()
                    .assign(&mut value, leaf())
                    .is_err());
                assert_eq!(value, before);
            }

            #[test]
            fn successive_assignments_cannot_bypass_the_limit() {
                let mut value = leaf();
                for depth in 1..=LIMIT {
                    let input = "/x".repeat(depth);
                    Pointer::parse(&input)
                        .unwrap()
                        .assign(&mut value, leaf())
                        .unwrap();
                }
                let before = value.clone();
                let input = "/x".repeat(LIMIT + 1);
                assert!(Pointer::parse(&input)
                    .unwrap()
                    .assign(&mut value, leaf())
                    .is_err());
                assert_eq!(value, before);
            }

            #[test]
            fn existing_deep_paths_and_root_replacement_are_preserved() {
                let mut value = nested(256, leaf(), true);
                let input = "/0".repeat(256);
                let ptr = Pointer::parse(&input).unwrap();
                assert_eq!(ptr.assign(&mut value, leaf()).unwrap(), Some(leaf()));
                assert_eq!(ptr.resolve(&value).unwrap(), &leaf());
                let replaced = Pointer::from_static("").assign(&mut value, leaf()).unwrap();
                assert!(replaced.is_some());
                assert_eq!(value, leaf());
            }

            #[test]
            fn leaf_only_insertion_below_deep_existing_paths_is_preserved() {
                let prefix = "/x".repeat(256);
                let mut value = nested(256, empty_object(), false);
                let input = format!("{prefix}/new");
                let ptr = Pointer::parse(&input).unwrap();
                assert_eq!(ptr.assign(&mut value, leaf()).unwrap(), None);
                assert_eq!(ptr.resolve(&value).unwrap(), &leaf());

                for token in ["/0", "/-"] {
                    let mut value = nested(256, Value::Array(vec![]), false);
                    let input = format!("{prefix}{token}");
                    assert_eq!(
                        Pointer::parse(&input)
                            .unwrap()
                            .assign(&mut value, leaf())
                            .unwrap(),
                        None
                    );
                    let input = format!("{prefix}/0");
                    assert_eq!(
                        Pointer::parse(&input).unwrap().resolve(&value).unwrap(),
                        &leaf()
                    );
                }
            }

            #[test]
            fn caller_supplied_subtrees_are_not_depth_checked() {
                let mut value = empty_object();
                Pointer::from_static("/child")
                    .assign(&mut value, nested(256, leaf(), true))
                    .unwrap();
                let input = format!("/child{}", "/0".repeat(256));
                assert_eq!(
                    Pointer::parse(&input).unwrap().resolve(&value).unwrap(),
                    &leaf()
                );

                let mut value = leaf();
                Pointer::from_static("/x")
                    .assign(&mut value, nested(256, leaf(), true))
                    .unwrap();
                let input = format!("/x{}", "/0".repeat(256));
                assert_eq!(
                    Pointer::parse(&input).unwrap().resolve(&value).unwrap(),
                    &leaf()
                );
            }

            #[test]
            fn index_errors_keep_their_precedence() {
                let mut value = Value::Array(vec![]);
                for (token, is_bounds) in [("/2", true), ("/wrong", false)] {
                    let input = format!("{token}{}", "/x".repeat(LIMIT));
                    let err = Pointer::parse(&input)
                        .unwrap()
                        .assign(&mut value, leaf())
                        .unwrap_err();
                    assert_eq!(err.is_out_of_bounds(), is_bounds);
                    assert_eq!(err.is_failed_to_parse_index(), !is_bounds);
                    assert_eq!(err.position(), 0);
                    assert_eq!(err.offset(), 0);
                }
                assert_eq!(value, Value::Array(vec![]));
            }

            #[test]
            fn shallow_escaped_empty_and_wide_paths_are_preserved() {
                let mut value = empty_object();
                let ptr = Pointer::from_static("/a~1b//~0/0");
                ptr.assign(&mut value, leaf()).unwrap();
                assert_eq!(ptr.resolve(&value).unwrap(), &leaf());

                let mut value = empty_object();
                for i in 0..512 {
                    let input = format!("/key{i}");
                    Pointer::parse(&input)
                        .unwrap()
                        .assign(&mut value, leaf())
                        .unwrap();
                }
                let Value::$object(obj) = value else {
                    panic!("expected object");
                };
                assert_eq!(obj.len(), 512);

                let mut value = Value::Array(vec![]);
                for _ in 0..512 {
                    Pointer::from_static("/-")
                        .assign(&mut value, leaf())
                        .unwrap();
                }
                let Value::Array(array) = value else {
                    panic!("expected array");
                };
                assert_eq!(array.len(), 512);
            }
        }
    };
}

#[cfg(all(feature = "json", feature = "resolve"))]
expansion_tests!(
    json,
    serde_json::Value,
    Object,
    serde_json::Value::Null,
    127
);
#[cfg(all(feature = "toml", feature = "resolve"))]
expansion_tests!(toml, toml::Value, Table, toml::Value::Integer(7), 79);
