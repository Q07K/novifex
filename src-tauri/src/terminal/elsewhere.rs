//! There are no terminals on this system yet. The page offers no shell, and hears why if it wants one all the same.

pub mod clipboard {
    pub fn text() -> Result<String, &'static str> {
        Err(crate::NOT_YET)
    }
}

pub mod shells {
    use super::super::Size;
    use super::pty::Pty;
    use std::convert::Infallible;
    use std::fs::File;

    pub const NONE: &str = crate::NOT_YET;

    /// Nobody can make one.
    pub struct Shell(Infallible);

    impl Shell {
        pub fn id(&self) -> &'static str {
            match self.0 {}
        }

        pub fn parts(&self) -> u32 {
            match self.0 {}
        }

        pub fn start(&self, _folder: &str, _: Size) -> std::io::Result<(Pty, File, File)> {
            match self.0 {}
        }
    }

    pub fn all() -> Vec<Shell> {
        Vec::new()
    }
}

pub mod pty {
    use super::super::Size;
    use std::convert::Infallible;
    use std::fs::File;
    use std::time::Duration;

    /// Nobody can make one.
    pub struct Pty(Infallible);

    impl Pty {
        pub fn resize(&self, _: Size) {
            match self.0 {}
        }

        pub fn close_console(&self) {
            match self.0 {}
        }

        pub fn wait(&self, _: Duration) -> Option<u32> {
            match self.0 {}
        }

        pub fn count(&self) -> u32 {
            match self.0 {}
        }

        pub fn names(&self) -> Vec<String> {
            match self.0 {}
        }

        pub fn end(&self) {
            match self.0 {}
        }
    }

    /// Nobody knows. So whoever reads waits a moment for more.
    pub fn ready(_: &File) -> usize {
        0
    }

    pub fn build() -> u32 {
        0
    }
}
