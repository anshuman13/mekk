package no.pradhan.agentview.nativeapp.workspace

// What the Files page shows of a project, as the Explorer on the Mac (`workspace/files/rules.rs`).
enum class FilesShown(val label: String) {
    Every("Every file"),
    Changed("Only changed"),
    Ignored("Also the ones git ignores")
}

private val NEW = setOf("?", "A", "U")

// "New" or "Changed" for git's letter of a file.
fun changeWord(status: String) = if (status in NEW) "New" else "Changed"

// The changed files that are there, with their folders open.
fun changedRows(files: List<GitFile>): List<TreeRow> {
    val dirs = mutableMapOf<String, MutableMap<String, Boolean>>("" to mutableMapOf())
    for (file in files.filter { it.status != "D" }) {
        val parts = file.path.trimEnd('/').split('/')
        parts.indices.forEach { i ->
            val parent = parts.take(i).joinToString("/")
            dirs.getOrPut(parent) { mutableMapOf() }.putIfAbsent(parts[i], i < parts.lastIndex)
        }
    }
    val listed = dirs.mapValues { (_, names) ->
        names.map { (name, dir) -> DirEntry(name, dir) }.sortedWith(compareBy({ !it.dir }, { it.name }))
    }
    return treeRows(listed, listed.keys, true).first
}

private const val MOST_NAMED = 50

// The files with these letters in their name, those that start with them first, then those with them in a folder.
fun filesNamed(files: List<String>, typed: String): List<String> {
    val q = typed.trim().lowercase()
    if (q.isEmpty()) return emptyList()
    fun rank(path: String): Int {
        val name = path.substringAfterLast('/').lowercase()
        return when {
            name.startsWith(q) -> 0
            q in name -> 1
            q in path.lowercase() -> 2
            else -> -1
        }
    }
    return files.map { it to rank(it) }.filter { it.second >= 0 }
        .sortedWith(compareBy({ it.second }, { it.first.substringAfterLast('/').length }, { it.first }))
        .take(MOST_NAMED).map { it.first }
}
