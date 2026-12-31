//! What this adapter offers of each contract it speaks: every operation but those LazyLibrarian never
//! does, each named with why.

use lemonfiber_contract::capabilities::{books, indexer, library};
use lemonfiber_contract::{Named, Reasoned, Spoken};

use super::collecting::REMOVES_NOTHING;
use super::curating::{
    BOOKS_ALONE, NOT_RECOUNTED, NO_CLIENT_TEST, NO_FOLDERS, NO_FORMATS, NO_HARDLINKS, NO_MUSIC,
    NO_PROFILES, NO_QUEUE, NO_RECORDS, NO_REGRAB, NO_RELEASES, NO_SIZES, NO_UNQUEUE, NO_UPGRADES,
};

/// The minor of `indexer.pull` it knows every operation and field up to.
const PULL_MINOR: u32 = 1;

/// The minor of `library.curate` it knows every operation and field up to.
const LIBRARY_MINOR: u32 = lemonfiber_ports::service::TEXT_IDS;

/// The minor of `books.curate` it knows every operation and field up to.
const BOOKS_MINOR: u32 = 3;

/// Each operation of `library.curate` LazyLibrarian never does.
const NOT_CURATED: &[Reasoned] = &[
    never(library::curate::lookup::OPERATION, BOOKS_ALONE),
    never(library::curate::add_plan::OPERATION, BOOKS_ALONE),
    never(library::curate::add::OPERATION, BOOKS_ALONE),
    never(library::curate::catalogued::OPERATION, BOOKS_ALONE),
    never(library::curate::held_title::OPERATION, BOOKS_ALONE),
    never(library::curate::request::OPERATION, BOOKS_ALONE),
    never(library::curate::remove::OPERATION, BOOKS_ALONE),
    never(library::curate::files::OPERATION, BOOKS_ALONE),
    never(library::curate::delete_files::OPERATION, BOOKS_ALONE),
    never(
        library::curate::test_download_clients::OPERATION,
        NO_CLIENT_TEST,
    ),
    never(library::curate::register_root_folder::OPERATION, NO_FOLDERS),
    never(library::curate::root_folders::OPERATION, NO_FOLDERS),
    never(library::curate::quality_profiles::OPERATION, NO_PROFILES),
    never(library::curate::search_upgrades::OPERATION, NO_UPGRADES),
    never(library::curate::cutoff_unmet::OPERATION, NO_UPGRADES),
    never(library::curate::custom_formats::OPERATION, NO_FORMATS),
    never(library::curate::remove_custom_format::OPERATION, NO_FORMATS),
    never(library::curate::matched::OPERATION, NO_FORMATS),
    never(library::curate::hardlinks::OPERATION, NO_HARDLINKS),
    never(library::curate::set_hardlinks::OPERATION, NO_HARDLINKS),
    never(library::curate::records::OPERATION, NO_RECORDS),
    never(library::curate::carry::OPERATION, NO_RECORDS),
    never(library::curate::queue::OPERATION, NO_QUEUE),
    never(library::curate::probe_releases::OPERATION, NO_RELEASES),
    never(library::curate::apply_music_format::OPERATION, NO_MUSIC),
    never(library::curate::downloading::OPERATION, NO_SIZES),
    never(library::curate::unqueue::OPERATION, NO_UNQUEUE),
    never(library::curate::grab::OPERATION, NO_REGRAB),
    never(library::curate::events::OPERATION, NOT_RECOUNTED),
];

/// Each operation of `books.curate` LazyLibrarian never does.
const NOT_COLLECTED: &[Reasoned] = &[never(books::curate::remove::OPERATION, REMOVES_NOTHING)];

/// Each contract this adapter speaks, and what it offers of it.
pub(crate) const SPEAKS: &[Spoken] = &[
    indexer::pull::speaking(PULL_MINOR),
    library::curate::speaking(LIBRARY_MINOR).without(NOT_CURATED),
    books::curate::speaking(BOOKS_MINOR).without(NOT_COLLECTED),
];

/// `operation`, refused whatever is asked, with `why`.
const fn never(operation: Named, why: &'static str) -> Reasoned {
    Reasoned { operation, why }
}
