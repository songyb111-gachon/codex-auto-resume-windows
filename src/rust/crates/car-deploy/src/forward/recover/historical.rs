use super::*;
pub(super) fn recover(_: &Installation<'_>,_:&Folder,_:&Store<'_>,io:&mut Services<'_,impl Environment,impl Transport>)->Result<Option<Resolution>>{Err(defer(io.out,Recovery::Reconcile))}
