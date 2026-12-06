//! The standard namespaces a `using namespace` directive may nominate (06
//! §6.14.1, §6.14.3 rule 6; w3-modules.md §1.4): `std`, and the closed
//! list of its sub-namespaces, `std::chrono`, `std::this_thread`,
//! `std::filesystem` and, from C++20, `std::numbers`, `std::ranges` and
//! `std::views`.
//!
//! A *use namespace* block's field stores one of them as `::` and its
//! qualified name (`::std::chrono`, w3-modules.md §2.9), which no symbol ID
//! can be. A sub-namespace adds its header to the module's `.cpp`; the
//! names it declares come from the standard-name table
//! ([`crate::std_names::STD_SUB_NAMES`]).

use serde::Serialize;

use crate::headers::Header;
use crate::reserved_names::GLOBAL_NAMES;
use crate::sast::CppStandard;
use crate::std_names::{STD_NAMES, STD_SUB_NAMES, StdName, StdNameKind, std_name, std_sub_name};

/// A standard namespace a directive may nominate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StdNamespace {
    /// `std`.
    Std,
    /// `std::chrono`, with `<chrono>`.
    Chrono,
    /// `std::this_thread`, with `<thread>`.
    ThisThread,
    /// `std::filesystem`, with `<filesystem>`.
    Filesystem,
    /// `std::numbers`, with `<numbers>` (C++20).
    Numbers,
    /// `std::ranges`, with `<ranges>` (C++20).
    Ranges,
    /// `std::views`, with `<ranges>` (C++20).
    Views,
}

impl StdNamespace {
    /// Every one, in the list's order (06 §6.14.3 rule 2: directives are
    /// written `std` first, then the sub-namespaces in this order).
    pub const ALL: [StdNamespace; 7] = [
        Self::Std,
        Self::Chrono,
        Self::ThisThread,
        Self::Filesystem,
        Self::Numbers,
        Self::Ranges,
        Self::Views,
    ];

    /// The one a namespace field's value names (`::std`, `::std::chrono`),
    /// if any.
    pub fn from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|ns| ns.value() == value)
    }

    /// The value a namespace field stores for it (`::std::chrono`).
    pub fn value(self) -> &'static str {
        match self {
            Self::Std => "::std",
            Self::Chrono => "::std::chrono",
            Self::ThisThread => "::std::this_thread",
            Self::Filesystem => "::std::filesystem",
            Self::Numbers => "::std::numbers",
            Self::Ranges => "::std::ranges",
            Self::Views => "::std::views",
        }
    }

    /// Its qualified name, as a directive writes it (`std::chrono`).
    pub fn path(self) -> &'static str {
        let value = self.value();
        value.strip_prefix("::").unwrap_or(value)
    }

    /// Its name after `std::` for a sub-namespace (`chrono`), `None` for
    /// `std`.
    pub fn sub(self) -> Option<&'static str> {
        self.path().strip_prefix("std::")
    }

    /// The header a directive naming it adds to its `.cpp`; `None` for
    /// `std`, which any standard header declares (a file with none gets
    /// `<cstddef>`, 06 §6.14.3 rule 2).
    pub fn header(self) -> Option<Header> {
        let name = match self {
            Self::Std => return None,
            Self::Chrono => "<chrono>",
            Self::ThisThread => "<thread>",
            Self::Filesystem => "<filesystem>",
            Self::Numbers => "<numbers>",
            Self::Ranges | Self::Views => "<ranges>",
        };
        Header::standard(name)
    }

    /// The oldest C++ standard that has it (`B2C-E0703` before).
    pub fn since(self) -> CppStandard {
        match self {
            Self::Numbers | Self::Ranges | Self::Views => CppStandard::Cpp20,
            _ => CppStandard::Cpp17,
        }
    }

    /// What it declares called `name` in a standard of the year `year` (17,
    /// 20, 23, 26), from the standard-name table.
    pub fn declares(self, name: &str, year: u8) -> Option<StdNameKind> {
        let entry = match self.sub() {
            None => std_name(name),
            Some(sub) => std_sub_name(sub, name),
        };
        entry.filter(|entry| entry.since <= year).map(|entry| entry.kind)
    }

    /// Every name it declares in a standard of the year `year`, sorted.
    pub fn names(self, year: u8) -> impl Iterator<Item = &'static str> {
        let table: &'static [StdName] = match self.sub() {
            None => STD_NAMES,
            Some(sub) => STD_SUB_NAMES
                .iter()
                .find(|(name, _)| *name == sub)
                .map_or(&[], |(_, names)| names),
        };
        table
            .iter()
            .filter(move |entry| entry.since <= year)
            .map(|entry| entry.name)
    }
}

/// Whether the standard headers declare `name` in the global namespace too
/// (`remove`, `abs`): a sub-namespace's name like that is never written
/// short, since C's function of the name would join overload resolution
/// (06 §6.14.5 rule 2).
pub fn declared_globally(name: &str) -> bool {
    GLOBAL_NAMES.binary_search(&name).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_name_each_namespace_once() {
        for ns in StdNamespace::ALL {
            assert_eq!(StdNamespace::from_value(ns.value()), Some(ns));
            assert_eq!(format!("::{}", ns.path()), ns.value());
        }
        assert_eq!(StdNamespace::from_value("::std::literals"), None);
        assert_eq!(StdNamespace::from_value("std::chrono"), None);
        assert_eq!(StdNamespace::Std.sub(), None);
        assert_eq!(StdNamespace::Views.sub(), Some("views"));
    }

    #[test]
    fn the_cpp20_namespaces_need_cpp20_and_add_their_headers() {
        for (ns, header, since) in [
            (StdNamespace::Chrono, "<chrono>", CppStandard::Cpp17),
            (StdNamespace::ThisThread, "<thread>", CppStandard::Cpp17),
            (StdNamespace::Filesystem, "<filesystem>", CppStandard::Cpp17),
            (StdNamespace::Numbers, "<numbers>", CppStandard::Cpp20),
            (StdNamespace::Ranges, "<ranges>", CppStandard::Cpp20),
            (StdNamespace::Views, "<ranges>", CppStandard::Cpp20),
        ] {
            assert_eq!(ns.header().map(Header::as_str), Some(header), "{ns:?}");
            assert_eq!(ns.since(), since, "{ns:?}");
        }
        assert_eq!(StdNamespace::Std.header(), None);
        assert_eq!(StdNamespace::Std.since(), CppStandard::Cpp17);
    }

    #[test]
    fn the_table_knows_what_each_namespace_declares() {
        assert_eq!(StdNamespace::Std.declares("cout", 17), Some(StdNameKind::Object));
        assert!(StdNamespace::Chrono.declares("seconds", 17).is_some());
        assert!(StdNamespace::Chrono.declares("cout", 17).is_none());
        assert!(StdNamespace::ThisThread.declares("sleep_for", 17).is_some());
        assert!(StdNamespace::Filesystem.declares("exists", 17).is_some());
        assert!(StdNamespace::Numbers.declares("pi", 20).is_some());
        assert!(StdNamespace::Numbers.declares("pi", 17).is_none());
        assert!(StdNamespace::Ranges.declares("sort", 20).is_some());
        assert!(StdNamespace::Views.declares("iota", 20).is_some());
        assert!(StdNamespace::Chrono.names(17).any(|name| name == "seconds"));
        assert!(StdNamespace::Std.names(17).any(|name| name == "cout"));
        assert_eq!(StdNamespace::Numbers.names(17).count(), 0);
        assert!(declared_globally("remove") && declared_globally("abs"));
        assert!(!declared_globally("seconds"));
    }
}
