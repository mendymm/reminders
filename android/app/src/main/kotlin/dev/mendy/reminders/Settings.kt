package dev.mendy.reminders

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.mendy.reminders.core.BenchmarkCase
import dev.mendy.reminders.core.BenchmarkListener
import dev.mendy.reminders.core.BenchmarkOutcome
import dev.mendy.reminders.core.BenchmarkRow
import dev.mendy.reminders.core.argon2idBenchmarkCases
import dev.mendy.reminders.core.runArgon2idBenchmark
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Locale

@Composable
internal fun SettingsScreen(onBack: () -> Unit) {
    BackHandler(onBack = onBack)
    Scaffold(modifier = Modifier.fillMaxSize()) { contentPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(contentPadding)
                .padding(16.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = onBack) { Text("Back") }
                Text("Settings", style = MaterialTheme.typography.headlineMedium)
            }
            Argon2Benchmark()
        }
    }
}

private val columnWeights = listOf(1.1f, 0.6f, 0.6f, 1f, 1.3f)

@Composable
private fun Argon2Benchmark() {
    val cases = remember { argon2idBenchmarkCases() }
    // Filled in the order of `cases`, one outcome per finished case.
    val results = remember { mutableStateListOf<BenchmarkOutcome>() }
    var running by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val view = LocalView.current

    // A sleeping screen would throttle the CPU and skew the times.
    DisposableEffect(running) {
        view.keepScreenOn = running
        onDispose { view.keepScreenOn = false }
    }

    Text("Argon2id benchmark", style = MaterialTheme.typography.titleLarge)
    Text(
        "Times ${cases.size} parameter sets with one random password and salt. " +
            "It takes a minute or more, and the largest sets need up to 2 GiB of memory.",
    )
    Button(
        enabled = !running,
        onClick = {
            results.clear()
            error = null
            running = true
            scope.launch {
                val failure = withContext(Dispatchers.IO) {
                    val job = coroutineContext.job
                    runCatching {
                        runArgon2idBenchmark(
                            object : BenchmarkListener {
                                // Leaving the screen cancels the scope, which stops the run.
                                override fun onRow(row: BenchmarkRow): Boolean {
                                    results.add(row.outcome)
                                    return job.isActive
                                }
                            },
                        )
                    }.exceptionOrNull()
                }
                if (failure != null) error = failure.message ?: failure::class.simpleName
                running = false
            }
        },
    ) { Text(if (running) "Running ${results.size} / ${cases.size}" else "Run benchmark") }
    error?.let { Text(it, color = MaterialTheme.colorScheme.error) }

    if (running || results.isNotEmpty()) {
        val style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace)
        TableRow(listOf("Mem MiB", "p", "t", "Mac ms", "Phone ms"), style)
        cases.forEachIndexed { index, case ->
            val outcome = results.getOrNull(index)
            val phone = when {
                outcome is BenchmarkOutcome.Done -> formatMillis(outcome.millis)
                outcome is BenchmarkOutcome.Failed -> "failed"
                running && index == results.size -> "running"
                else -> ""
            }
            TableRow(
                listOf(
                    case.memMib.toString(),
                    case.parallelism.toString(),
                    case.iterations.toString(),
                    formatMillis(case.referenceMs),
                    phone,
                ),
                style,
                lastColor = if (outcome is BenchmarkOutcome.Failed) {
                    MaterialTheme.colorScheme.error
                } else {
                    Color.Unspecified
                },
            )
        }
        results.forEachIndexed { index, outcome ->
            if (outcome is BenchmarkOutcome.Failed) {
                Text(
                    "${describe(cases[index])}: ${outcome.reason}",
                    color = MaterialTheme.colorScheme.error,
                )
            }
        }
    }
}

@Composable
private fun TableRow(cells: List<String>, style: TextStyle, lastColor: Color = Color.Unspecified) {
    Row(modifier = Modifier.fillMaxWidth()) {
        cells.forEachIndexed { column, text ->
            Text(
                text = text,
                modifier = Modifier.weight(columnWeights[column]),
                style = style,
                color = if (column == cells.lastIndex) lastColor else Color.Unspecified,
                textAlign = if (column == 0) TextAlign.Start else TextAlign.End,
            )
        }
    }
}

private fun describe(case: BenchmarkCase): String =
    "${case.memMib} MiB, p=${case.parallelism}, t=${case.iterations}"

private fun formatMillis(millis: Double): String = String.format(Locale.ROOT, "%.0f", millis)
