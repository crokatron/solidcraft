//! Saves named scan regions with source identities, compact facet intervals, hidden state
//! and a topology digest. Older designs default to no regions. A topology-changing edit
//! makes a saved selection stale rather than selecting unrelated facets. Earlier releases
//! warn about the newer format and retain the unknown saved-region field.
