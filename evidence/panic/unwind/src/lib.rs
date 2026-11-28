#[no_mangle] pub extern "C" fn caught(i:usize)->i32{ match std::panic::catch_unwind(||{ let v=[1u32,2]; v[i] }){Ok(v)=>v as i32,Err(_)=>-1} }
