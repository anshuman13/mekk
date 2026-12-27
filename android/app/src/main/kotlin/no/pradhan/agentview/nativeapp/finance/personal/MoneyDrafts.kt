package no.pradhan.agentview.nativeapp.finance.personal

// What was typed in the forms of your money and not saved yet. It is kept in memory only, so closing the app drops it.
class MoneyDrafts {
    class Draft(val first: PersonalForm, val form: PersonalForm, val at: Long)

    private val drafts = mutableMapOf<String, Draft>()

    private fun keyOf(edit: PersonalEdit) = when (edit) {
        is PersonalEdit.Cash -> "cash:${edit.account?.id.orEmpty()}"
        is PersonalEdit.Slip -> "slip:${edit.payslip?.month.orEmpty()}:${edit.month}"
        else -> edit.toString()
    }

    fun of(edit: PersonalEdit): Draft? = drafts[keyOf(edit)]

    fun keep(edit: PersonalEdit, first: PersonalForm, form: PersonalForm, now: Long) {
        if (form == first) forget(edit) else drafts[keyOf(edit)] = Draft(first, form, now)
    }

    fun forget(edit: PersonalEdit) {
        drafts -= keyOf(edit)
    }
}

// The draft over what the form says now: a field that was not typed in takes the newer value.
fun resumed(draft: MoneyDrafts.Draft, now: PersonalForm): PersonalForm {
    val values = now.values.mapValues { (k, v) ->
        draft.form.values[k]?.takeIf { it != draft.first.values[k] } ?: v
    }
    val lines = draft.form.lines.takeIf { it != draft.first.lines } ?: now.lines
    return PersonalForm(values, lines, draft.form.chosen)
}
