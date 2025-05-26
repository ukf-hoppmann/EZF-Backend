/// Imports the `KindOfOperation` enum or struct from the `Operation` module within the current crate.
///
/// This allows direct usage of `KindOfOperation` in this file without needing to prefix it with `Operation::`.
use crate::Operation::KindOfOperation;
use Entities::Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction};

#[derive(Default, Clone)]
pub struct Protocol {
    pub userfunction: KindOfUserFunction,
    pub repoType: KindOfRepoType,
    pub accesstype: KindOfDataAccessType,
    pub operation: KindOfOperation,
    pub params: String,
}

impl Protocol {
    // This method will help users to discover the builder
    pub fn builder() -> ProtocolBuilder {
        ProtocolBuilder::default()
    }
}

#[derive(Default)]
pub struct ProtocolBuilder {
    // Probably lots of optional fields.
    userfunction: KindOfUserFunction,
    repoType: KindOfRepoType,
    accesstype: KindOfDataAccessType,
    operation: KindOfOperation,
    params: String,
}

impl ProtocolBuilder {
    pub fn new(
        userfunction: KindOfUserFunction,
        repoType: KindOfRepoType,
        accesstype: KindOfDataAccessType,
        operation: KindOfOperation,
        params: &str,
    ) -> ProtocolBuilder {
        // Set the minimally required fields of Foo.
        ProtocolBuilder {
            userfunction,
            repoType,
            accesstype,
            operation,
            params: String::from(params),
        }
    }

    pub fn userfunction(mut self, userfunction: KindOfUserFunction) -> ProtocolBuilder {
        // Set the name on the builder itself, and return the builder by value.
        self.userfunction = userfunction;
        self
    }

    pub fn repoType(mut self, repoType: KindOfRepoType) -> ProtocolBuilder {
        // Set the name on the builder itself, and return the builder by value.
        self.repoType = repoType;
        self
    }

    pub fn accesstype(mut self, accesstype: KindOfDataAccessType) -> ProtocolBuilder {
        // Set the name on the builder itself, and return the builder by value.
        self.accesstype = accesstype;
        self
    }

    pub fn operation(mut self, operation: KindOfOperation) -> ProtocolBuilder {
        // Set the name on the builder itself, and return the builder by value.
        self.operation = operation;
        self
    }

    pub fn args(mut self, params: &str) -> ProtocolBuilder {
        // Set the name on the builder itself, and return the builder by value.
        self.params = String::from(params);
        self
    }

    // If we can get away with not consuming the Builder here, that is an
    // advantage. It means we can use the FooBuilder as a template for constructing
    // many Foos.
    pub fn build(self) -> Protocol {
        // Create a Foo from the FooBuilder, applying all settings in FooBuilder
        // to Foo.
        Protocol {
            userfunction: self.userfunction,
            repoType: self.repoType,
            accesstype: self.accesstype,
            operation: self.operation,
            params: self.params,
        }
    }

    pub fn string(self) -> String {
        let usr = self.userfunction.to_string();
        let reop = self.repoType.to_string();
        let access = self.accesstype.to_string();
        let operation = self.operation;

        let protocolStr = format!("{}|{}|{}|{}={}", usr, reop, access, operation, self.params);
        protocolStr
    }
}
