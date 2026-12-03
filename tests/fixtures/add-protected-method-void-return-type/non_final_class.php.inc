<?php

class Base
{
    protected function log($message)
    {
        echo $message;
    }

    protected function hook()
    {
    }
}

class Child extends Base
{
    protected function log($message)
    {
        echo 'child: ' . $message;
    }
}
-----
<?php

class Base
{
    protected function log($message): void
    {
        echo $message;
    }

    protected function hook()
    {
    }
}

class Child extends Base
{
    protected function log($message): void
    {
        echo 'child: ' . $message;
    }
}
