<?php

abstract class Service
{
    public function __construct()
    {
    }

    public function run()
    {
    }

    protected function prepare()
    {
    }

    private function value()
    {
        return 1;
    }

    private function items()
    {
        yield 1;
    }

    private function fail()
    {
        throw new \RuntimeException();
    }

    private function failEverywhere($value)
    {
        if ($value) {
            throw new \RuntimeException();
        } else {
            throw new \LogicException();
        }
    }

    /**
     * @return mixed
     */
    private function documented()
    {
    }

    private function typed(): int
    {
        return 1;
    }

    abstract protected function hook();
}
