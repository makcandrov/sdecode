use quick_impl::quick_impl;
use syn_solidity::{SolIdent, SolPath};
use syn_solidity_eval::{Resolved, Resolver, ResolverResult};

use crate::pp::{PPContract, PPFile, UserDefinedItem};

#[derive(Debug, Clone, Copy)]
pub struct Scope<'a> {
    pub file: &'a PPFile<'a>,
    pub contract: Option<&'a PPContract<'a>>,
}

#[derive(Debug, Clone)]
#[quick_impl]
pub struct Scoped<'a, T> {
    #[quick_impl(impl Deref, impl DerefMut)]
    pub inner: T,
    pub scope: Scope<'a>,
}

impl<'a> Scope<'a> {
    pub const fn top_level(file: &'a PPFile<'a>) -> Self {
        Self {
            file,
            contract: None,
        }
    }

    pub const fn in_contract(&self, contract: &'a PPContract<'a>) -> Self {
        Self {
            file: self.file,
            contract: Some(contract),
        }
    }

    pub const fn top_level_scopped<T>(&self, inner: T) -> Scoped<'a, T> {
        Scoped {
            inner,
            scope: Self::top_level(self.file),
        }
    }

    pub const fn in_contract_scopped<T>(
        &self,
        inner: T,
        contract: &'a PPContract<'a>,
    ) -> Scoped<'a, T> {
        Scoped {
            inner,
            scope: self.in_contract(contract),
        }
    }

    pub fn user_defined_item_ident(
        &self,
        ident: &SolIdent,
    ) -> Option<Scoped<'a, &'a UserDefinedItem<'a>>> {
        if let Some(contract) = &self.contract
            && let Some(udi) = contract.udis.get(&ident.0)
        {
            return Some(self.in_contract_scopped(udi, contract));
        }
        self.file
            .udis
            .get(&ident.0)
            .map(|udi| self.top_level_scopped(udi))
    }

    pub fn user_defined_item_path<'b, 'c>(
        &'b self,
        path: &'c SolPath,
    ) -> Result<Scoped<'a, &'a UserDefinedItem<'a>>, &'c SolIdent> {
        let mut path_iter = path.iter();
        let first = path_iter.next().expect("path must not be empty");

        if let Some(contract) = &self.contract
            && let Some(udi) = contract.udis.get(&first.0)
        {
            if let Some(next) = path_iter.next() {
                return Err(next);
            } else {
                return Ok(self.in_contract_scopped(udi, contract));
            }
        }

        let udi = self.file.udis.get(&first.0).ok_or(first)?;

        if let Some(next) = path_iter.next() {
            if let Some(contract) = udi.as_contract() {
                let udi = contract.udis.get(&next.0).ok_or(next)?;
                Ok(self.in_contract_scopped(udi, contract))
            } else {
                Err(next)
            }
        } else {
            Ok(self.top_level_scopped(udi))
        }
    }
}

fn resolve_constant<'a>(
    Scoped { inner, scope }: Scoped<'a, &'a UserDefinedItem<'a>>,
) -> ResolverResult<'a, Scope<'a>> {
    let UserDefinedItem::Variable(var) = inner else {
        return Err("expected variable");
    };

    if !var.raw.attributes.has_constant() {
        return Err("non constant variable");
    }

    let Some((_, expr)) = &var.raw.initializer else {
        return Err("this variable doesn't have an initializer, its value cannot be resolved");
    };

    Ok(Resolved {
        expr,
        resolver: scope,
    })
}

impl<'a> Resolver<'a> for Scope<'a> {
    type Error = &'static str;

    fn resolve(&self, path: &SolPath) -> ResolverResult<'a, Self> {
        let udi = self
            .user_defined_item_path(path)
            .map_err(|_| "item not found")?;
        resolve_constant(udi)
    }

    fn resolve_ident(&self, ident: &SolIdent) -> ResolverResult<'a, Self> {
        let udi = self
            .user_defined_item_ident(ident)
            .ok_or("item not found")?;
        resolve_constant(udi)
    }
}
