use core::fmt::Display;

use std::io;

use io::BufRead;

use io::BufWriter;
use io::Write;

#[derive(Debug, PartialEq, Default)]
pub struct BasicStat {
    pub count_total: u64,
    pub count_non_finite: u64,
    pub max_abs_err: f64,
    pub max_rel_err: f64,
}

impl Display for BasicStat {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> Result<(), core::fmt::Error> {
        let Self {
            count_total,
            count_non_finite,
            max_abs_err,
            max_rel_err,
        } = self;

        writeln!(formatter, "count_total:{count_total}")?;
        writeln!(formatter, "count_non_finite:{count_non_finite}")?;
        writeln!(formatter, "max_abs_err:{max_abs_err}")?;
        writeln!(formatter, "max_rel_err:{max_rel_err}")?;
        Ok(())
    }
}

pub fn abs_err(orig: f64, bf: u16) -> f64 {
    let bf32: u32 = bf.into();
    let shifted: u32 = bf32 << 16;
    let decoded: f32 = f32::from_bits(shifted);
    let b64: f64 = decoded.into();
    let diff: f64 = orig - b64;
    diff.abs()
}

pub fn rel_err(err_abs: f64, orig: f64, min: f64) -> f64 {
    let orig_abs: f64 = orig.abs();
    let denom: f64 = orig_abs.max(min);
    err_abs / denom
}

impl BasicStat {
    pub fn from_pairs<I>(mut pairs: I, min: f64) -> Result<Self, io::Error>
    where
        I: Iterator<Item = Result<(f32, u16), io::Error>>,
    {
        pairs.try_fold(Self::default(), |state, next| {
            let pair = next?;
            let (orig, compressed) = pair;
            let orig64: f64 = orig.into();
            let err_abs: f64 = abs_err(orig64, compressed);
            let err_rel: f64 = rel_err(err_abs, orig64, min);
            let is_finite: bool = orig.is_finite();
            let non_finite: u64 = (!is_finite) as u64;

            let count_total: u64 = state.count_total + 1;
            let count_non_finite: u64 = state.count_non_finite + non_finite;
            let max_abs_err: f64 = match is_finite {
                true => err_abs.max(state.max_abs_err),
                false => state.max_abs_err,
            };
            let max_rel_err: f64 = match is_finite {
                true => err_rel.max(state.max_rel_err),
                false => state.max_rel_err,
            };
            Ok(Self {
                count_total,
                count_non_finite,
                max_abs_err,
                max_rel_err,
            })
        })
    }
}

impl BasicStat {
    pub fn from_originals<I, C>(originals: I, min: f64, conv: C) -> Result<Self, io::Error>
    where
        I: Iterator<Item = Result<f32, io::Error>>,
        C: Fn(f32) -> u16,
    {
        let mapd = originals.map(|rslt| rslt.map(|orig: f32| (orig, conv(orig))));
        Self::from_pairs(mapd, min)
    }
}

pub fn real2bfloat16_simple(f: f32) -> u16 {
    let bits: u32 = f.to_bits();
    let shifted: u32 = bits >> 16;
    shifted as u16
}

impl BasicStat {
    pub fn from_originals_simple<I>(originals: I, min: f64) -> Result<Self, io::Error>
    where
        I: Iterator<Item = Result<f32, io::Error>>,
    {
        Self::from_originals(originals, min, real2bfloat16_simple)
    }
}

pub const MIN_DENOM_DEFAULT: f64 = 1e-12;

#[derive(Debug, PartialEq, Clone, Copy)]
pub struct SimpleConfig {
    pub min_denom: f64,
}

impl Default for SimpleConfig {
    fn default() -> Self {
        Self {
            min_denom: MIN_DENOM_DEFAULT,
        }
    }
}

impl SimpleConfig {
    pub fn originals2stat<I>(&self, originals: I) -> Result<BasicStat, io::Error>
    where
        I: Iterator<Item = Result<f32, io::Error>>,
    {
        BasicStat::from_originals_simple(originals, self.min_denom)
    }
}

pub fn rdr2reals_le<R>(mut rdr: R) -> impl Iterator<Item = Result<f32, io::Error>>
where
    R: BufRead,
{
    let mut buf: [u8; 4] = [0; 4];
    std::iter::from_fn(move || {
        let rslt = rdr.read_exact(&mut buf);
        let Err(e) = rslt else {
            let orig: f32 = f32::from_le_bytes(buf);
            return Some(Ok(orig));
        };

        let kind = e.kind();
        match kind {
            io::ErrorKind::UnexpectedEof => None,
            _ => Some(Err(e)),
        }
    })
}

impl SimpleConfig {
    pub fn rdr2reals2stat<R>(&self, rdr: R) -> Result<BasicStat, io::Error>
    where
        R: BufRead,
    {
        let i = rdr2reals_le(rdr);
        self.originals2stat(i)
    }
}

pub fn wtr2sink_simple<W>(mut wtr: W) -> impl FnMut(&BasicStat) -> Result<(), io::Error>
where
    W: Write,
{
    move |s: &BasicStat| write!(&mut wtr, "{s}")
}

impl SimpleConfig {
    pub fn rdr2reals2stat2sink<R, S>(&self, rdr: R, mut sink: S) -> Result<(), io::Error>
    where
        R: BufRead,
        S: FnMut(&BasicStat) -> Result<(), io::Error>,
    {
        let stat: BasicStat = self.rdr2reals2stat(rdr)?;
        sink(&stat)
    }
}

impl SimpleConfig {
    pub fn rdr2reals2stat2wtr<R, W>(&self, rdr: R, mut wtr: W) -> Result<(), io::Error>
    where
        R: BufRead,
        W: Write,
    {
        self.rdr2reals2stat2sink(rdr, wtr2sink_simple(&mut wtr))?;
        wtr.flush()
    }
}

impl SimpleConfig {
    pub fn stdin2reals2stat2stdout(&self) -> Result<(), io::Error> {
        let o = io::stdout();
        let mut ol = o.lock();
        self.rdr2reals2stat2wtr(io::stdin().lock(), BufWriter::new(&mut ol))?;
        ol.flush()
    }
}
