//! The pieces of the plugin system that don't touch the database: manifests, archives, assets and the sandbox.

pub mod archive;
pub mod assets;
pub mod manifest;
pub mod runtime;

pub use archive::{ArchiveError, Contents, PluginFiles};
pub use manifest::{
    Area, BlockType, Column, ColumnType, Field, FieldKind, Frequency, Manifest, Permissions, PluginEvent, Route, Table,
    Verb,
};
pub use runtime::{Host, NoHost, RuntimeError, Sandbox, Storage};
