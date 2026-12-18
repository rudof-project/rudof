# rudof SHACL test suite

These tests use the manifest format of the [W3C SHACL test suite](../data-shapes/shacl12-test-suite).
They cover cases that the W3C suite does not cover yet, such as the reproductions of rudof issues.
The harness in [`../shacl_testsuite.rs`](../shacl_testsuite.rs) runs them as the `rudof` suite.

Each test has `mf:status sht:approved`. The test file is also its data graph and its shapes graph.
Blank nodes in the expected report have labels, so that they match the blank nodes of the data graph.
