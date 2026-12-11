//! Request input reaching the sinks of Symfony and Doctrine.

mod common;

use common::example;

#[test]
fn doctrine_queries_from_request() {
    example(
        "sql-from-request",
        r#"<?php
namespace App\Controller;

use Doctrine\DBAL\Connection;
use Doctrine\ORM\EntityManagerInterface;
use Symfony\Bundle\FrameworkBundle\Controller\AbstractController;
use Symfony\Component\HttpFoundation\Request;

class PostController extends AbstractController
{
    public function search(Request $request, Connection $conn, EntityManagerInterface $em)
    {
        $id = $request->query->get('id');
        $a = $conn->executeQuery('SELECT * FROM post WHERE id = ' . $request->query->get('id')); // want "request input from `$request->query->get('id')` reaches the SQL query"
        $b = $conn->fetchAllAssociative("SELECT * FROM post WHERE id = $id"); // want "request input from `$request->query->get('id')` reaches the SQL query"
        $c = $conn->executeQuery('SELECT * FROM post WHERE id = ?', [$id]);
        $d = $em->createQuery("SELECT p FROM App\Entity\Post p WHERE p.title = '" . $request->query->get('t') . "'"); // want "request input from `$request->query->get('t')` reaches the SQL query"
        $q = $request->query->get('q');
        $e = $em->getRepository(Post::class)->createQueryBuilder('p')->where("p.title = '" . $q . "'"); // want "request input from `$request->query->get('q')` reaches the SQL query"
        $f = $em->getRepository(Post::class)->createQueryBuilder('p')->where('p.title = :q')->setParameter('q', $q);
        return [$a, $b, $c, $d, $e, $f];
    }

    public function laravelStyle($query, Request $request)
    {
        // A column and a value, as Laravel's builder takes them.
        return $query->where('title', $request->query->get('q'));
    }
}
"#,
    );
}

#[test]
fn symfony_redirects_from_request() {
    example(
        "redirect-from-request",
        r#"<?php
namespace App\Controller;

use Symfony\Bundle\FrameworkBundle\Controller\AbstractController;
use Symfony\Component\HttpFoundation\RedirectResponse;
use Symfony\Component\HttpFoundation\Request;

class LoginController extends AbstractController
{
    public function back(Request $request)
    {
        if ($request->query->get('mode') === 'a') {
            return $this->redirect($request->query->get('next')); // want "request input from `$request->query->get('next')` reaches the redirect"
        }
        if ($request->query->get('mode') === 'b') {
            return new RedirectResponse($request->get('next')); // want "request input from `$request->get('next')` reaches the redirect"
        }
        return $this->redirect($this->generateUrl('home'));
    }
}
"#,
    );
}

/// A target that starts with the site's own scheme and host and a `/`, or with a path longer
/// than `/`, stays on the site (Part-DB); a lone `/` does not, as `//evil.example` has it.
#[test]
fn symfony_redirects_that_start_on_the_site() {
    example(
        "redirect-from-request",
        r#"<?php
namespace App\Controller;

use Symfony\Bundle\FrameworkBundle\Controller\AbstractController;
use Symfony\Component\HttpFoundation\Request;

class PartController extends AbstractController
{
    public function back(Request $request)
    {
        $referer = $request->query->get('back');
        if (is_string($referer) && str_starts_with($referer, $request->getSchemeAndHttpHost() . '/')) {
            return $this->redirect($referer);
        }
        $next = $request->query->get('next');
        if (str_starts_with($next, '/parts/')) {
            return $this->redirect($next);
        }
        $other = $request->query->get('other');
        if (str_starts_with($other, '/')) {
            return $this->redirect($other); // want "request input from `$request->query->get('other')` reaches the redirect"
        }
        return $this->redirect($this->generateUrl('home'));
    }
}
"#,
    );
}

#[test]
fn laravel_redirects_from_request() {
    example(
        "redirect-from-request",
        r#"<?php
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Redirect;

function back(Request $request)
{
    if ($request->has('a')) {
        return redirect()->to($request->input('next')); // want "request input from `$request->input('next')` reaches the redirect"
    }
    if ($request->has('b')) {
        return Redirect::away($request->next); // want "request input from `$request->next` reaches the redirect"
    }
    return redirect()->to('/home');
}
"#,
    );
}

#[test]
fn symfony_files_from_request() {
    example(
        "path-from-request",
        r#"<?php
namespace App\Controller;

use Symfony\Bundle\FrameworkBundle\Controller\AbstractController;
use Symfony\Component\HttpFoundation\BinaryFileResponse;
use Symfony\Component\HttpFoundation\Request;

class DownloadController extends AbstractController
{
    public function get(Request $request)
    {
        if ($request->query->has('raw')) {
            return new BinaryFileResponse('/var/data/' . $request->query->get('f')); // want "request input from `$request->query->get('f')` reaches the file path or URL"
        }
        return $this->file('/var/data/' . $request->query->get('f')); // want "request input from `$request->query->get('f')` reaches the file path or URL"
    }

    public function report()
    {
        return $this->file('/var/data/report.pdf');
    }
}
"#,
    );
}
