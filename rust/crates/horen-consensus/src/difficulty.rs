#![forbid(unsafe_code)]
use super::PowTarget;
use primitive_types::{U256,U512};

pub const TARGET_BLOCK_SECONDS:u64=120;
pub const DIFFICULTY_WINDOW:usize=60;
pub const MAX_SOLVE_TIME_SECONDS:u64=TARGET_BLOCK_SECONDS*6;
pub const MEDIAN_TIME_WINDOW:usize=11;
pub const FUTURE_TIME_LIMIT_SECONDS:u64=TARGET_BLOCK_SECONDS*DIFFICULTY_WINDOW as u64/20;

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct WorkSample { pub timestamp:u64, pub target:PowTarget }

pub fn next_pow_target(samples:&[WorkSample])->Result<PowTarget,DifficultyError>{
    if samples.len()!=DIFFICULTY_WINDOW+1 { return Err(DifficultyError::WrongWindowLength); }
    let max_256=U512::from(U256::MAX);
    let mut difficulty_sum=U512::from(0u64);
    let mut weighted_solve_time=U512::from(0u64);
    for index in 1..samples.len(){
        let target=U256::from_big_endian(samples[index].target.as_bytes());
        if target.is_zero(){return Err(DifficultyError::ZeroHistoricalTarget);}
        let difficulty=max_256/U512::from(target);
        if difficulty.is_zero(){return Err(DifficultyError::InvalidHistoricalDifficulty);}
        difficulty_sum+=difficulty;
        let raw=samples[index].timestamp.saturating_sub(samples[index-1].timestamp);
        let solve=raw.clamp(1,MAX_SOLVE_TIME_SECONDS);
        weighted_solve_time+=U512::from(solve)*U512::from(index as u64);
    }
    if weighted_solve_time.is_zero(){return Err(DifficultyError::InvalidWeightedSolveTime);}
    let average=difficulty_sum/U512::from(DIFFICULTY_WINDOW as u64);
    let triangular=(DIFFICULTY_WINDOW as u64)*(DIFFICULTY_WINDOW as u64+1)/2;
    let weighted_target_time=U512::from(triangular*TARGET_BLOCK_SECONDS);
    let mut next=(average*weighted_target_time)/weighted_solve_time;
    let one=U512::from(1u64);
    if next<one{next=one;}
    if next>max_256{next=max_256;}
    let difficulty=U256::try_from(next).map_err(|_|DifficultyError::ArithmeticOverflow)?;
    let mut target=U256::MAX/difficulty;
    if target.is_zero(){target=U256::from(1u64);}
    Ok(PowTarget::new(target.to_big_endian()))
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum DifficultyError { WrongWindowLength,ZeroHistoricalTarget,InvalidHistoricalDifficulty,InvalidWeightedSolveTime,ArithmeticOverflow }

#[cfg(test)]
mod tests{
 use super::*;
 fn samples(interval:u64,target:[u8;32])->Vec<WorkSample>{
  (0..=DIFFICULTY_WINDOW).map(|h|WorkSample{timestamp:h as u64*interval,target:PowTarget::new(target)}).collect()
 }
 #[test] fn minimum_difficulty_and_target_interval_are_stable(){
  let h=samples(TARGET_BLOCK_SECONDS,[0xff;32]);
  assert_eq!(next_pow_target(&h),Ok(PowTarget::new([0xff;32])));
 }
 #[test] fn faster_blocks_raise_difficulty(){
  let h=samples(60,[0x7f;32]);
  let next=next_pow_target(&h).unwrap();
  assert!(U256::from_big_endian(next.as_bytes())<U256::from_big_endian(&[0x7f;32]));
 }
 #[test] fn slower_blocks_lower_difficulty(){
  let h=samples(240,[0x7f;32]);
  let next=next_pow_target(&h).unwrap();
  assert!(U256::from_big_endian(next.as_bytes())>U256::from_big_endian(&[0x7f;32]));
 }
 #[test] fn timestamp_deltas_are_clamped(){
  let h=samples(0,[0xff;32]);
  assert!(next_pow_target(&h).is_ok());
  let h=samples(u64::MAX/(DIFFICULTY_WINDOW as u64+1),[0xff;32]);
  assert!(next_pow_target(&h).is_ok());
 }
 #[test] fn incomplete_history_and_zero_target_fail(){
  let mut h=samples(120,[0xff;32]);
  assert_eq!(next_pow_target(&h[..DIFFICULTY_WINDOW]),Err(DifficultyError::WrongWindowLength));
  h[1].target=PowTarget::new([0;32]);
  assert_eq!(next_pow_target(&h),Err(DifficultyError::ZeroHistoricalTarget));
 }
}
