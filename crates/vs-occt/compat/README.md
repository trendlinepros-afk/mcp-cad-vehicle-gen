`NCollection_AliasedArray.hxx` from OCCT 7.6.3 (LGPL 2.1 with the OCCT exception, unmodified).
Ubuntu's `libocct-foundation-dev` 7.6.3 package omits it, so `build.rs` adds this folder to the
include path only when the OCCT install lacks the header.
