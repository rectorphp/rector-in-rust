<?php

class Mailer
{
}

class MailerTest extends \PHPUnit\Framework\TestCase
{
    public function test(): void
    {
        $this->createMock(Mailer::class);
    }
}
-----
<?php

class Mailer
{
}

final class MailerTest extends \PHPUnit\Framework\TestCase
{
    public function test(): void
    {
        $this->createMock(Mailer::class);
    }
}
