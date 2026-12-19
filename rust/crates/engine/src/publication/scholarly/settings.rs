//! Text spellings shared by command lines, configuration and language
//! adapters. The typed writer never infers a fallback for an unknown value.
use super::{BitsVersion, FigureFormat, JatsVersion, MathMode, Package, Profile, ReferenceStyle, References, TagSet};
use crate::{Error, Result};
use std::str::FromStr;

macro_rules! choices {
    ($name:ident, $($spelling:literal => $variant:ident),+ $(,)?)=>{
        impl FromStr for $name{
            type Err=Error;
            fn from_str(v:&str)->Result<Self>{
                match v{
                    $($spelling=>Ok(Self::$variant),)+
                    _=>Err(Error::Configuration(format!("unknown {} {v:?}, expected {}",stringify!($name),[$($spelling,)+].join(", ")))),
                }
            }
        }
        impl $name{
            /// Stable option spelling for integrations.
            pub fn key(self)->&'static str{match self{$(Self::$variant=>$spelling,)+}}
        }
    }
}
choices!(TagSet,"publishing"=>Publishing,"archiving"=>Archiving,"authoring"=>Authoring);
choices!(JatsVersion,"1.4"=>V14,"1.3"=>V13);
choices!(BitsVersion,"2.2"=>V22,"2.1"=>V21);
choices!(Profile,"none"=>General,"pmc"=>Pmc,"scielo"=>Scielo);
choices!(MathMode,"mathml+tex"=>Both,"mathml"=>MathMl,"tex"=>Tex);
choices!(ReferenceStyle,"numbered"=>Numbered,"configured"=>Configured);
choices!(References,"both"=>Both,"mixed"=>Mixed,"element"=>Element);
choices!(FigureFormat,"original"=>Original,"tiff"=>Tiff,"png"=>Png);
choices!(Package,"zip"=>Zip,"pmc"=>Pmc,"meca"=>Meca);
