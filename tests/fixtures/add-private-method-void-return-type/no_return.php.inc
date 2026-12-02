<?php

final class Logger
{
    private function record($message)
    {
        $this->messages[] = $message;
    }

    private function stop()
    {
        if ($this->done) {
            return;
        }
    }

    private function callback()
    {
        $callback = function () {
            return 1;
        };
    }
}
-----
<?php

final class Logger
{
    private function record($message): void
    {
        $this->messages[] = $message;
    }

    private function stop(): void
    {
        if ($this->done) {
            return;
        }
    }

    private function callback(): void
    {
        $callback = function () {
            return 1;
        };
    }
}
