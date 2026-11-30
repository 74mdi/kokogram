package app.kokogram

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import app.kokogram.design.KokogramPalette
import uniffi.kokogram_ffi.FfiMdKind
import uniffi.kokogram_ffi.parseMarkdown

/** Appends a message as styled runs. The parsing is kokogram-client-core's, so every client reads the same grammar. */
private fun AnnotatedString.Builder.appendMentionText(text: String, base: SpanStyle, c: KokogramPalette, mention: String?) {
    if (mention.isNullOrBlank()) {
        withStyle(base) { append(text) }
        return
    }
    val regex = Regex("(^|[^A-Za-z0-9_.-])(@${Regex.escape(mention)})(?=$|[^A-Za-z0-9_.-])", RegexOption.IGNORE_CASE)
    var last = 0
    for (match in regex.findAll(text)) {
        append(text.substring(last, match.range.first))
        append(match.groupValues[1])
        withStyle(base.merge(SpanStyle(background = c.mention, fontWeight = FontWeight.Medium))) { append(match.groupValues[2]) }
        last = match.range.last + 1
    }
    append(text.substring(last))
}

fun AnnotatedString.Builder.appendMarkdown(content: String, c: KokogramPalette, mention: String? = null) {
    val blocks = parseMarkdown(content)
    blocks.forEachIndexed { n, block ->
        if (n > 0) append("\n")
        val quote = block.kind == FfiMdKind.QUOTE
        if (quote) withStyle(SpanStyle(color = c.ink3)) { append("\u258e ") }
        for (s in block.spans) {
            var st = SpanStyle(color = if (quote) c.ink2 else Color.Unspecified)
            if (s.bold) st = st.merge(SpanStyle(fontWeight = FontWeight.Medium))
            if (s.italic) st = st.merge(SpanStyle(fontStyle = FontStyle.Italic))
            if (s.strike) st = st.merge(SpanStyle(textDecoration = TextDecoration.LineThrough))
            if (s.code) st = st.merge(SpanStyle(fontFamily = FontFamily.Monospace, background = c.surface2))
            if (s.spoiler) st = st.merge(SpanStyle(background = c.surface2, color = c.ink3))
            val link = s.link
            when {
                link != null -> {
                    pushStringAnnotation("url", link)
                    withStyle(st.merge(SpanStyle(color = c.accent, textDecoration = TextDecoration.Underline))) { append(s.text) }
                    pop()
                }
                else -> appendMentionText(s.text, st, c, mention)
            }
        }
    }
}

/** Opens an http(s) address in the browser. Nothing else is ever launched from a message. */
fun openLink(ctx: Context, url: String) {
    if (!(url.startsWith("https://") || url.startsWith("http://"))) return
    runCatching { ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
}
