use clap::ValueEnum;

/// What to do after a test fails
#[derive(Copy, Clone, PartialEq, Eq, ValueEnum, Debug, Default)]
pub enum RunMode {
    /// Run all the tests
    #[default]
    CollectErrors,
    /// Stop
    FailFirstError,
}
