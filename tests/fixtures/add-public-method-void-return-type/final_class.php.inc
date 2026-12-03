<?php

final class Mailer
{
    public function send($message)
    {
        $this->transport->send($message);
    }

    function legacy()
    {
        echo 'no visibility is public';
    }

    public function fail()
    {
        throw new \RuntimeException();
    }
}
-----
<?php

final class Mailer
{
    public function send($message): void
    {
        $this->transport->send($message);
    }

    function legacy(): void
    {
        echo 'no visibility is public';
    }

    public function fail(): void
    {
        throw new \RuntimeException();
    }
}
