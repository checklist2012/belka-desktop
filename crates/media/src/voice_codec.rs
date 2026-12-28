//! Independent IMA ADPCM frames, full 24 kHz with compressed 12 kHz transition mode.
use crate::Samples;
const STEPS: [i32;89] = [7,8,9,10,11,12,13,14,16,17,19,21,23,25,28,31,34,37,41,45,50,55,60,66,73,80,88,97,107,118,130,143,157,173,190,209,230,253,279,307,337,371,408,449,494,544,598,658,724,796,876,963,1060,1166,1282,1411,1552,1707,1878,2066,2272,2499,2749,3024,3327,3660,4026,4428,4871,5358,5894,6484,7132,7845,8630,9493,10442,11487,12635,13899,15289,16818,18500,20350,22385,24623,27086,29794,32767];
const CHANGES: [i32;8] = [-1,-1,-1,-1,2,4,6,8];
fn advance(p: &mut i32, index: &mut usize, code: u8) {
    let step = STEPS[*index];
    let diff = (step>>3) + (if code&4 != 0 {step} else {0}) + (if code&2 != 0 {step>>1} else {0}) + (if code&1 != 0 {step>>2} else {0});
    *p = (*p + if code&8 != 0 {-diff} else {diff}).clamp(-32768,32767);
    *index = (*index as i32 + CHANGES[(code&7) as usize]).clamp(0,88) as usize;
}
pub fn encode(samples: &Samples, kind: u8, high_quality: bool) -> Vec<u8> {
    let n=if kind==0 && !high_quality {240} else {480};
    let sample=|i:usize| if n==240 {(samples[2*i] as i32+samples[2*i+1] as i32)/2} else {samples[i] as i32};
    let mut p=sample(0);
    let mut index=0;
    let max_diff=(1..8).map(|i|(sample(i)-sample(i-1)).abs()).max().unwrap_or(0);
    while index<88 && STEPS[index]*2<max_diff {index+=1;}
    let mut out=vec![0;4+n/2];
    out[..2].copy_from_slice(&(p as i16).to_le_bytes()); out[2]=index as u8;
    for i in 1..n {
        let mut delta=sample(i)-p;
        let mut code=0;
        if delta<0 {code=8;delta=-delta;}
        let step=STEPS[index];
        if delta>=step {code|=4;delta-=step;}
        if delta >= (step>>1) {code|=2;delta-=step>>1;}
        if delta >= (step>>2) {code|=1;}
        advance(&mut p,&mut index,code);
        out[4+(i-1)/2]|=code<<(((i-1)%2)*4);
    }
    out
}
pub fn decode(bytes: &[u8], kind: u8) -> Option<Samples> {
    let n=if kind==0 && bytes.len()==124 {240} else {480};
    if bytes.len()!=4+n/2 || bytes[2]>88 || bytes[3]!=0 {return None;}
    let mut p=i16::from_le_bytes([bytes[0],bytes[1]]) as i32;
    let mut index=bytes[2] as usize;
    let mut src=[0i16;480];src[0]=p as i16;
    for i in 1..n {
        let code=(bytes[4+(i-1)/2]>>(((i-1)%2)*4))&15;
        advance(&mut p,&mut index,code);src[i]=p as i16;
    }
    if n==480 {return Some(src);}
    let mut pcm=[0i16;480];
    for i in 0..n {pcm[2*i]=src[i];pcm[2*i+1]=((src[i] as i32+src[(i+1).min(n-1)] as i32)/2) as i16;}
    Some(pcm)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn packet_sizes_and_silence() {
        for kind in [0,3] {
            let data=encode(&[0;480],kind,true);
            assert_eq!(data.len(),244);
            if kind==0 { assert_eq!(encode(&[0;480],kind,false).len(),124); }
            assert!(decode(&data,kind).unwrap().iter().all(|v|v.abs()<10));
            assert!(decode(&data[..3],kind).is_none());
        }
    }
}

#[cfg(test)]
mod shared_wire_vector {
    use super::*;
    fn hash(bytes: impl IntoIterator<Item=u8>) -> u32 {
        bytes.into_iter().fold(2166136261u32, |h,b| (h ^ u32::from(b)).wrapping_mul(16777619))
    }
    #[test]
    fn web_android_vector() {
        let pcm: Samples = std::array::from_fn(|i| ((i * 97) % 16000) as i16 - 8000);
        for (kind,hq,encoded,decoded) in [(0,true,0xc84db429,0xfb8e4843),(0,false,0x048c134a,0xadac7bb6),(3,true,0xc84db429,0xfb8e4843)] {
            let frame = encode(&pcm, kind, hq);
            assert_eq!(hash(frame.iter().copied()), encoded);
            assert_eq!(hash(decode(&frame,kind).unwrap().into_iter().flat_map(i16::to_le_bytes)), decoded);
        }
    }
}
