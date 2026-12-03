<?php

class Base
{
    public function hook()
    {
    }

    public function overridden()
    {
        echo 'base';
    }

    public function fail()
    {
        throw new \RuntimeException('implement in child');
    }
}

final class Child extends Base
{
    public function overridden()
    {
        return 'child';
    }
}

final class WithTrait
{
    use SomeTrait;

    public function run()
    {
        echo 'trait may declare run()';
    }
}

trait SomeTrait
{
    public function run()
    {
        echo 'trait method';
    }
}

final class SomeCommand extends Command
{
    public function execute()
    {
        echo 'must return an exit code';
    }
}
