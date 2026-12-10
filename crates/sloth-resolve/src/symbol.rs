// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Tabella dei simboli e scope lessicali per il Resolver di Sloth (M-04).

use sloth_syntax::ast::Span;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SymbolId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScopeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Param,
    Const,
    Fn,
    Part,
    Assembly,
    Plate,
    Local,
    FnParam,
    ForVar,
    Import,
    Builtin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub id: SymbolId,
    pub name: String,
    pub kind: SymbolKind,
    pub scope: ScopeId,
    /// `None` per i simboli predefiniti della stdlib.
    pub decl_span: Option<Span>,
}

#[derive(Debug, Clone, Default)]
pub struct Scope {
    pub parent: Option<ScopeId>,
    pub bindings: HashMap<String, SymbolId>,
}

#[derive(Debug, Clone, Default)]
pub struct SymbolTable {
    pub symbols: Vec<Symbol>,
    pub scopes: Vec<Scope>,
    /// Mappa dall'offset iniziale (`Span.start`) di un riferimento (`Ident` / `Path`) al `SymbolId` risolto.
    pub resolutions: HashMap<u32, SymbolId>,
}

impl SymbolTable {
    pub fn new() -> Self {
        let mut table = Self::default();
        table.new_scope(None); // Scope 0 = root / stdlib
        table
    }

    pub fn new_scope(&mut self, parent: Option<ScopeId>) -> ScopeId {
        let id = ScopeId(self.scopes.len() as u32);
        self.scopes.push(Scope {
            parent,
            bindings: HashMap::new(),
        });
        id
    }

    pub fn define(
        &mut self,
        scope: ScopeId,
        name: impl Into<String>,
        kind: SymbolKind,
        decl_span: Option<Span>,
    ) -> Result<SymbolId, SymbolId> {
        let name = name.into();
        if let Some(&existing) = self.scopes[scope.0 as usize].bindings.get(&name) {
            return Err(existing);
        }
        let id = SymbolId(self.symbols.len() as u32);
        self.symbols.push(Symbol {
            id,
            name: name.clone(),
            kind,
            scope,
            decl_span,
        });
        self.scopes[scope.0 as usize].bindings.insert(name, id);
        Ok(id)
    }

    /// Definisce `name` sostituendo un eventuale simbolo omonimo nello stesso scope
    /// (un `let`/`param`/`const` con nome di builtin copre il builtin, M-51b).
    pub fn define_shadow(
        &mut self,
        scope: ScopeId,
        name: impl Into<String>,
        kind: SymbolKind,
        decl_span: Option<Span>,
    ) -> SymbolId {
        let name = name.into();
        let id = SymbolId(self.symbols.len() as u32);
        self.symbols.push(Symbol {
            id,
            name: name.clone(),
            kind,
            scope,
            decl_span,
        });
        self.scopes[scope.0 as usize].bindings.insert(name, id);
        id
    }

    /// Ricerca in posizione di chiamata: salta le variabili, trova solo builtin, `fn` e `part`.
    pub fn lookup_callable(&self, mut scope: ScopeId, name: &str) -> Option<SymbolId> {
        loop {
            let s = &self.scopes[scope.0 as usize];
            if let Some(&id) = s.bindings.get(name)
                && matches!(
                    self.symbols[id.0 as usize].kind,
                    SymbolKind::Builtin | SymbolKind::Fn | SymbolKind::Part
                )
            {
                return Some(id);
            }
            scope = s.parent?;
        }
    }

    pub fn lookup(&self, mut scope: ScopeId, name: &str) -> Option<SymbolId> {
        loop {
            let s = &self.scopes[scope.0 as usize];
            if let Some(&id) = s.bindings.get(name) {
                return Some(id);
            }
            scope = s.parent?;
        }
    }

    pub fn get(&self, id: SymbolId) -> &Symbol {
        &self.symbols[id.0 as usize]
    }

    pub fn visible_names(&self, mut scope: ScopeId) -> Vec<&str> {
        let mut names = Vec::new();
        loop {
            let s = &self.scopes[scope.0 as usize];
            for k in s.bindings.keys() {
                names.push(k.as_str());
            }
            match s.parent {
                Some(p) => scope = p,
                None => break,
            }
        }
        names.sort_unstable();
        names.dedup();
        names
    }
}
