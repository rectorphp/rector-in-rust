<?php

final class Validator
{
    private function check($value)
    {
        if ($value === null) {
            throw new \InvalidArgumentException();
        }
    }
}
-----
<?php

final class Validator
{
    private function check($value): void
    {
        if ($value === null) {
            throw new \InvalidArgumentException();
        }
    }
}
