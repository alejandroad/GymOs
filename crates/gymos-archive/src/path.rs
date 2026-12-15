/*! Where in an archive a value is, for error messages. */

use core::fmt;

use crate::error::ArchiveError;

/**
 * A place in the document, such as `sessions[3].entries[0].note`.
 *
 * Each step borrows the one before it, so walking a large file allocates
 * nothing; only an error writes the path out.
 */
#[derive(Debug, Clone, Copy)]
pub(crate) enum Path<'a> {
    /** The whole document. */
    Root,
    /** A field of an object, by its JSON name. */
    Field(&'a Self, &'static str),
    /** An element of a list, from 0. */
    Item(&'a Self, usize),
}

impl Path<'_> {
    /** The field `name` of the object here. */
    pub(crate) const fn field(&self, name: &'static str) -> Path<'_> {
        Path::Field(self, name)
    }

    /** The element `index` of the list here. */
    pub(crate) const fn item(&self, index: usize) -> Path<'_> {
        Path::Item(self, index)
    }

    /** The error for a value here that a rule rejects. */
    pub(crate) fn invalid(&self, reason: &'static str) -> ArchiveError {
        ArchiveError::Invalid {
            path: self.to_string(),
            reason,
        }
    }
}

impl fmt::Display for Path<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Root => Ok(()),
            Self::Field(Path::Root, name) => f.write_str(name),
            Self::Field(parent, name) => write!(f, "{parent}.{name}"),
            Self::Item(parent, index) => write!(f, "{parent}[{index}]"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_reads_like_the_json() {
        let path = Path::Root;
        let path = path.field("sessions");
        let path = path.item(3);
        let path = path.field("entries");
        let path = path.item(0);
        assert_eq!(
            path.field("note").to_string(),
            "sessions[3].entries[0].note"
        );
    }
}
