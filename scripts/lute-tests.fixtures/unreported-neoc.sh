#!/bin/sh
# Stands in for a neoc whose reporter names only an expected gap's case while its total counts one more failure: a
# failure that went unreported must not let the file pass as GAP.
cat <<'REPORT'

==================================================
TEST RESULTS
==================================================

Failed Tests (1):

❌ gap.is not built
	tests/batteries/gap.test.luau:10
		eq: 1 ~= 2

--------------------------------------------------
Total:  3
Passed: 1 ✓
Failed: 2 ✗
==================================================

REPORT
exit 1
