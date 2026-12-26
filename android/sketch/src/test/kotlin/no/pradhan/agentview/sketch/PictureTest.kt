package no.pradhan.agentview.sketch

import android.graphics.Bitmap
import android.graphics.Canvas
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import io.github.anshuman13.tilework.ThemeMode
import io.github.anshuman13.tilework.TileworkTheme
import io.github.anshuman13.tilework.colors.Themes
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowLooper
import java.io.File

private const val SETTLE_MS = 300L

// Draws a sketch to pictures without a phone: one for each of its states, in light and dark.
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w393dp-h852dp-xhdpi")
class PictureTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()

    private var shown by mutableStateOf(0 to ThemeMode.Light)

    @Test fun pictures() {
        val file = System.getProperty("sketch")
        assumeTrue("no sketch was asked for", file != null)
        val out = File(System.getProperty("sketchOut")!!).apply { mkdirs() }
        val screen = Screen.read(File(file!!).readText())
        val still = RuntimeEnvironment.getApplication().contentResolver
        Settings.Global.putFloat(still, Settings.Global.ANIMATOR_DURATION_SCALE, 0f)
        rule.setContent {
            val (state, mode) = shown
            TileworkTheme(dark = Themes.Ink.dark, light = Themes.Ink.light, mode = mode) { SketchScreen(screen, state) }
        }
        screen.names.forEachIndexed { state, label ->
            for (mode in listOf(ThemeMode.Light, ThemeMode.Dark)) {
                rule.runOnUiThread { shown = state to mode }
                repeat(2) {
                    ShadowLooper.idleMainLooper()
                    rule.mainClock.advanceTimeBy(SETTLE_MS)
                }
                val slug = label.lowercase().replace(Regex("[^\\p{L}\\p{N}]"), "-")
                save(out.resolve("$slug-${mode.name.lowercase()}.png"))
            }
        }
    }

    private fun save(to: File) = rule.runOnUiThread {
        val view = rule.activity.window.decorView
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        view.draw(Canvas(bitmap))
        to.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        bitmap.recycle()
    }
}
