package com.kanhaji.singularity.ui.feedback

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import kotlinx.coroutines.delay

/**
 * Yields `true` after [delayMs] so heavyweight first-time View or LazyColumn inflation does
 * not contend with [AppNavDisplay]'s 400 ms navigation slide animation.
 */
@Composable
fun rememberTransitionSettled(delayMs: Long = 340L): Boolean {
    var settled by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        delay(delayMs)
        settled = true
    }
    return settled
}
