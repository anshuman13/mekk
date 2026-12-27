package no.pradhan.agentview.nativeapp.ops.pulls

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class BranchPrTest {
    private val prs = listOf(
        PullRequest(1, branch = "a"),
        PullRequest(2, branch = "feat", checks = "failure", review = "APPROVED")
    )

    @Test fun findsThePrOfTheBranch() {
        assertEquals(2, branchPr(prs, "feat")?.number)
        assertNull(branchPr(prs, "main"))
        assertNull(branchPr(listOf(PullRequest(3)), ""))
        assertEquals(1, branchPr(prs, "feat", 1)?.number)
        assertEquals(2, branchPr(prs, "feat", 9)?.number)
    }
}
