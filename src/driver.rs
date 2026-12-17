use std::path::PathBuf;
// use std::process::Command;
use std::{fs, io};

use miette::Diagnostic;
use thiserror::Error;
use tracing::info;

use crate::cor;
use crate::cor::sema::analyze;
use crate::cor::sema::error::SemanticError;
use crate::cor::sema::name_resolution::NameMap;
use crate::syntax::abstraction::abstract_module;
// use crate::codegen::codegen;
// use crate::elaboration::{ElaborationError, SymbolTable, elaborate};
// use crate::lowering::lower;
use crate::syntax::cst;
use crate::syntax::error::SyntaxError;
use crate::syntax::lexing::lex;
use crate::syntax::parsing::parse;
use crate::syntax::token::TokenArena;
use crate::util::span::{SourcePosition, Span};

type Result<T> = std::result::Result<T, DriverError>;

#[derive(Debug, Error, Diagnostic)]
pub enum DriverError {
    #[error(transparent)]
    Io(#[from] io::Error),

    #[error(transparent)]
    #[diagnostic(transparent)]
    Syntax(#[from] SyntaxError),

    #[error(transparent)]
    #[diagnostic(transparent)]
    Semantic(#[from] SemanticError),

    // #[error(transparent)]
    // #[diagnostic(transparent)]
    // Elaboration(#[from] ElaborationError),
    //
    // #[error("Running `nasm -f elf64 {assembly_path} -o {object_path}` failed.")]
    // Nasm {
    //     assembly_path: PathBuf,
    //     object_path: PathBuf,
    // },
    //
    // #[error("Running `cc {object_path} -o {executable_path}` failed.")]
    // Cc {
    //     object_path: PathBuf,
    //     executable_path: PathBuf,
    // },
    //
    #[error("The input path '{path}' is invalid.")]
    InvalidInputPath { path: PathBuf },

    #[error("The implicit output file '{path}' would overwrite the input file.")]
    ImplicitOutputFileOverwritesInputFile { path: PathBuf },
}

#[derive(Debug, Error, Diagnostic)]
#[error("{n} error{s} occurred", n = errors.len(), s = if errors.len() == 1 { "" } else { "s" })]
pub struct DriverErrors {
    #[related]
    pub errors: Vec<DriverError>,
}

pub struct Driver {
    input_path: PathBuf,
    source: String,
}

impl Driver {
    pub fn new(input_path: PathBuf) -> Result<Self> {
        if !input_path.is_file() || !input_path.file_name().is_some() {
            return Err(DriverError::InvalidInputPath { path: input_path });
        }

        info!("read file '{}'", input_path.display());
        let source = fs::read_to_string(&input_path).map_err(DriverError::Io)?;

        Ok(Self { input_path, source })
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn tokens(&self) -> TokenArena {
        info!("lex '{}'", self.input_path.display());
        lex(&self.source)
    }

    pub fn cst(&self) -> cst::Module<'_> {
        let tokens = self.tokens();

        info!("parse '{}'", self.input_path.display());
        parse(&self.source, tokens)
    }

    pub fn cor(&self) -> (cor::Program, Vec<DriverError>) {
        let cst = self.cst();

        info!("abstract '{}'", self.input_path.display());
        let (cor, errors) = abstract_module(cst);
        let errors = errors.into_iter().map(DriverError::from).collect();
        (cor, errors)
    }

    pub fn analyzed_cor(&self) -> (cor::Program, NameMap, Vec<DriverError>) {
        let (cor, mut errors) = self.cor();

        info!("analyze '{}'", self.input_path.display());
        let (name_map, errs) = analyze(&cor);
        errors.extend(errs.into_iter().map(DriverError::from));
        (cor, name_map, errors)
    }

    // pub fn elaborated_ast(&self) -> Result<(ast::Program, SymbolTable)> {
    //     let mut ast = self.ast()?;
    //
    //     info!("elaborate '{}'", self.input_path.display());
    //     let symbol_table = elaborate(&mut ast).map_err(DriverError::Elaboration)?;
    //     Ok((ast, symbol_table))
    // }
    //
    // pub fn tacky(&self) -> Result<tacky::Program> {
    //     let (ast, _) = self.elaborated_ast()?;
    //
    //     info!("lower '{}' to TACKY", self.input_path.display());
    //     let tacky = lower(&ast);
    //     Ok(tacky)
    // }
    //
    // pub fn assembly(&self) -> Result<asm::Program> {
    //     let tacky = self.tacky()?;
    //
    //     info!("codegen '{}'", self.input_path.display());
    //     let asm = codegen(&tacky);
    //     Ok(asm)
    // }
    //
    // pub fn assembly_to_file(&self, assembly_path: Option<PathBuf>) -> Result<PathBuf> {
    //     let assembly_path = match assembly_path {
    //         Some(path) => path,
    //         None => self.default_output_path(OutputFormat::Assembly)?,
    //     };
    //
    //     let asm = self.assembly()?;
    //
    //     info!(
    //         "emit assembly from '{}' to '{}'",
    //         self.input_path.display(),
    //         assembly_path.display()
    //     );
    //
    //     let file = fs::File::create(&assembly_path)?;
    //     let writer = io::BufWriter::new(file);
    //     let emitter = asm::Emitter::new(writer);
    //     emitter.emit(&asm)?;
    //
    //     Ok(assembly_path)
    // }
    //
    // pub fn object_to_file(
    //     &self,
    //     object_path: Option<PathBuf>,
    //     keep_build_artifacts: bool,
    // ) -> Result<PathBuf> {
    //     let object_path = match object_path {
    //         Some(path) => path,
    //         None => self.default_output_path(OutputFormat::Object)?,
    //     };
    //
    //     let assembly_path = self.assembly_to_file(None)?;
    //
    //     info!(
    //         "assemble '{}' to '{}' with `nasm`",
    //         assembly_path.display(),
    //         object_path.display()
    //     );
    //
    //     let status = Command::new("nasm")
    //         .args(["-f", "elf64"])
    //         .arg(&assembly_path)
    //         .arg("-o")
    //         .arg(&object_path)
    //         .status()?;
    //
    //     if !status.success() {
    //         return Err(DriverError::Nasm {
    //             assembly_path,
    //             object_path,
    //         });
    //     }
    //
    //     if !keep_build_artifacts {
    //         fs::remove_file(&assembly_path)?;
    //     }
    //
    //     Ok(object_path)
    // }
    //
    // pub fn executable_to_file(
    //     &self,
    //     executable_path: Option<PathBuf>,
    //     keep_build_artifacts: bool,
    // ) -> Result<PathBuf> {
    //     let executable_path = match executable_path {
    //         Some(path) => path,
    //         None => self.default_output_path(OutputFormat::Executable)?,
    //     };
    //
    //     let object_path = self.object_to_file(None, keep_build_artifacts)?;
    //
    //     info!(
    //         "link '{}' to '{}' with `cc`",
    //         object_path.display(),
    //         executable_path.display()
    //     );
    //
    //     let status = Command::new("cc")
    //         .arg(&object_path)
    //         .arg("-o")
    //         .arg(&executable_path)
    //         .status()?;
    //
    //     if !status.success() {
    //         return Err(DriverError::Cc {
    //             object_path,
    //             executable_path,
    //         });
    //     }
    //
    //     if !keep_build_artifacts {
    //         fs::remove_file(&object_path)?;
    //     }
    //
    //     Ok(executable_path)
    // }

    pub fn to_report(&self, error: DriverError) -> miette::Report {
        miette::Report::from(error).with_source_code(self.named_source())
    }

    /// Combine every accumulated error into a single report, or `None` if there were none.
    pub fn to_reports(&self, errors: Vec<DriverError>) -> Option<miette::Report> {
        if errors.is_empty() {
            return None;
        }

        let report = miette::Report::from(DriverErrors { errors });
        Some(report.with_source_code(self.named_source()))
    }

    fn named_source(&self) -> miette::NamedSource<String> {
        miette::NamedSource::new(self.input_path.display().to_string(), self.source.clone())
    }

    pub fn source_position(&self, offset: usize) -> Option<SourcePosition> {
        if offset >= self.source.len() {
            return None;
        }

        let before = &self.source[..offset];

        let row = before.chars().filter(|&c| c == '\n').count() + 1;
        let col = before
            .rsplit_once('\n')
            .map_or(before.chars().count(), |(_, line)| line.chars().count())
            + 1;

        Some(SourcePosition { row, col })
    }

    pub fn span_to_source_positions(
        &self,
        span: Span,
    ) -> (Option<SourcePosition>, Option<SourcePosition>) {
        let start = self.source_position(span.inner.start);
        let end = self.source_position(span.inner.end - 1);
        (start, end)
    }

    fn default_output_path(&self, format: OutputFormat) -> Result<PathBuf> {
        let mut path = self.input_path.clone();
        path.set_extension(format.extension());

        if path.exists() && path == self.input_path {
            return Err(DriverError::ImplicitOutputFileOverwritesInputFile { path });
        }

        Ok(path)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum OutputFormat {
    Assembly,
    Object,
    Executable,
}

impl OutputFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            OutputFormat::Assembly => "asm",
            OutputFormat::Object => "o",
            OutputFormat::Executable => "",
        }
    }
}
