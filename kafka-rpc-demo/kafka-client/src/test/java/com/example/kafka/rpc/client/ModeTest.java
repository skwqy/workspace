package com.example.kafka.rpc.client;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;

import org.junit.jupiter.api.Test;

class ModeTest {

    @Test
    void parsesCaseInsensitively() {
        assertThat(Mode.from("replying")).isEqualTo(Mode.REPLYING);
        assertThat(Mode.from("SHARED")).isEqualTo(Mode.SHARED);
        assertThat(Mode.from(" Raw ")).isEqualTo(Mode.RAW);
    }

    @Test
    void rejectsUnknownModeWithCandidateList() {
        assertThatThrownBy(() -> Mode.from("temp"))
                .isInstanceOf(IllegalArgumentException.class)
                .hasMessageContaining("replying|shared|raw");
    }
}
