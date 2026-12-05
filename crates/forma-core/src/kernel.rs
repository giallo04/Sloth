//! Scelta del backend geometrico: Manifold (WASM/nativo).

use forma_diag::{Diagnostic, SourceFile};
use forma_eval::KernelFactory;
use forma_kernel::GeometryKernel;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KernelChoice {
    /// Backend predefinito (Manifold).
    #[default]
    Auto,
    /// Esplicitamente Manifold.
    Manifold,
}

impl KernelChoice {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "manifold" => Some(Self::Manifold),
            _ => None,
        }
    }
}

/// Backend usato in questa build (per `forma version`).
pub fn default_kernel_name() -> &'static str {
    if cfg!(feature = "manifold") {
        "manifold-wasm"
    } else {
        "none (compile with --features manifold)"
    }
}

pub(crate) fn kernel_factory(choice: KernelChoice) -> Result<KernelFactory, String> {
    match choice {
        #[cfg(feature = "manifold")]
        KernelChoice::Auto | KernelChoice::Manifold => {
            forma_kernel_manifold::probe()
                .map_err(|e| format!("Manifold backend unavailable: {e}"))?;
            Ok(KernelFactory::new(|| -> Box<dyn GeometryKernel> {
                Box::new(
                    forma_kernel_manifold::ManifoldKernel::new()
                        .expect("ManifoldKernel::new failed after successful probe()"),
                )
            }))
        }

        #[cfg(not(feature = "manifold"))]
        KernelChoice::Auto | KernelChoice::Manifold => {
            Err("Manifold backend not compiled in (enable the `manifold` feature)".to_string())
        }
    }
}

/// Segnala nel report eventuali avvisi generati dal kernel geometrico.
pub(crate) fn note_kernel(
    sf: &SourceFile,
    name: &str,
    kernel: &dyn GeometryKernel,
    out: &mut Vec<Diagnostic>,
) {
    let st = kernel.stats();
    if st.dropped_components > 0 {
        out.push(Diagnostic::new(
            "W9903",
            format!(
                "`{name}`: {} disconnected fragment(s) smaller than one grid cell (volume < cell^3) were dropped from a field solid; use a finer `cell` or `quality` if they were intended",
                st.dropped_components
            ),
            sf.span(0, 0),
        ));
    }
}
